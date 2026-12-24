use exifkit::{
    tag,
    value::{Altitude, Rational},
    Error, Exif, ExifReader, ExifWriter, MakerNotePolicy,
};
use std::cell::RefCell;

thread_local! {
    static BUFFER: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
}

#[no_mangle]
pub extern "C" fn allocate(len: usize) -> *mut u8 {
    BUFFER.with_borrow_mut(|b| {
        b.resize(len, 0);
        b.as_mut_ptr()
    })
}

#[no_mangle]
pub extern "C" fn result_ptr() -> *const u8 {
    BUFFER.with_borrow(|b| b.as_ptr())
}

#[no_mangle]
pub extern "C" fn write_image(size: usize) -> i32 {
    process(|b| {
        let (image, edits) = b.split_at(size);
        edit(image, edits)
    })
}

#[no_mangle]
pub extern "C" fn read_cr3() -> i32 {
    process(|image| {
        if exifkit::container::Format::detect(image) != Some(exifkit::container::Format::Cr3) {
            return Err("Invalid CR3 header".into());
        }
        let (mut exif, _) = ExifReader::new().read(image)?;
        exif.set_thumbnail(None);
        exif.remove_unwritable();
        Ok(ExifWriter::new()
            .maker_note(MakerNotePolicy::Drop)
            .encode(&exif)?)
    })
}

fn process(f: impl FnOnce(&[u8]) -> Result<Vec<u8>, Box<dyn std::error::Error>>) -> i32 {
    BUFFER.with_borrow_mut(|b| match f(b) {
        Ok(bytes) => {
            *b = bytes;
            b.len() as i32
        }
        Err(error) => {
            *b = error.to_string().into_bytes();
            -(b.len() as i32)
        }
    })
}

fn edit(image: &[u8], edits: &[u8]) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
    let mut exif = match ExifReader::new().strict(true).read(image) {
        Ok((exif, _)) => exif,
        Err(Error::NoExif) => Exif::new(),
        Err(err) => return Err(err.into()),
    };
    let mut fields = std::str::from_utf8(edits)?.split_terminator('\0');
    while let Some(key) = fields.next() {
        let value = fields.next().ok_or("Missing image value")?;
        macro_rules! set {
            ($tag:ident, $v:expr) => {
                if value.is_empty() {
                    exif.remove(tag::$tag);
                } else {
                    exif.set(tag::$tag, $v)?;
                }
            };
        }
        let rational = || -> Result<Rational, Box<dyn std::error::Error>> {
            let v = value.parse::<f64>()?;
            if !(0.0..=4294.0).contains(&v) {
                return Err("Invalid rational value".into());
            }
            Ok(Rational::new((v * 1_000_000.0).round() as u32, 1_000_000))
        };
        match key {
            "coordinates" if value.is_empty() => exif.gps_mut().remove_coordinates(),
            "coordinates" => {
                let (lat, lon) = value.split_once(',').ok_or("Missing coordinate")?;
                exif.gps_mut().set_coordinates(lat.parse()?, lon.parse()?)?;
            }
            "altitude" if value.is_empty() => exif.gps_mut().remove_altitude(),
            "altitude" => exif
                .gps_mut()
                .set_altitude(Altitude::sea_level(value.parse()?))?,
            "gps_direction" => set!(GPS_IMG_DIRECTION, rational()?),
            "gps_direction_ref" => set!(GPS_IMG_DIRECTION_REF, value),
            "camera_make" => set!(MAKE, value),
            "camera_model" => set!(MODEL, value),
            "lens_model" => set!(LENS_MODEL, value),
            "software" => set!(SOFTWARE, value),
            "orientation" => set!(ORIENTATION, tag::Orientation::from(value.parse::<u16>()?)),
            "captured_local" => {
                set!(DATE_TIME_ORIGINAL, value);
                exif.remove(tag::SUB_SEC_TIME_ORIGINAL);
            }
            "captured_offset" => set!(OFFSET_TIME_ORIGINAL, value),
            "iso" => set!(PHOTOGRAPHIC_SENSITIVITY, vec![value.parse::<u16>()?]),
            "exposure_time" => set!(EXPOSURE_TIME, rational()?),
            "f_number" => set!(F_NUMBER, rational()?),
            "focal_length" => set!(FOCAL_LENGTH, rational()?),
            "focal_length_35mm" => set!(FOCAL_LENGTH_IN_35MM_FILM, value.parse::<u16>()?),
            "creator" => set!(ARTIST, value),
            "copyright" => set!(COPYRIGHT, value),
            "description" => set!(IMAGE_DESCRIPTION, value),
            _ => return Err("Unsupported EXIF field".into()),
        }
    }
    Ok(ExifWriter::new()
        .maker_note(MakerNotePolicy::RequireAnchored)
        .write(&exif, image)?)
}
