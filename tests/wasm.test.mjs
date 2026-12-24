import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import test from 'node:test';

const { instance } = await WebAssembly.instantiate(readFileSync('dist/exifkit.wasm'));
const wasm = instance.exports;

function run(input, edits) {
  const data = edits ? Buffer.concat([input, Buffer.from([...edits, ''].join('\0'))]) : input;
  const address = wasm.allocate(data.length);
  new Uint8Array(wasm.memory.buffer, address, data.length).set(data);
  const length = edits ? wasm.write_image(input.length) : wasm.read_cr3();
  const result = Buffer.from(new Uint8Array(wasm.memory.buffer, wasm.result_ptr(), Math.abs(length)));
  if (length <= 0) throw new Error(result.toString());
  return result;
}

const directory = Buffer.from('49492a00080000000300000104000100000000010000010104000100000080000000100102000600000032000000000000004d6f64656c00', 'hex');

test('ORF preserves the camera model through EXIF edits', () => {
  let image = Buffer.from(directory);
  image.writeUInt16LE(0x4f52, 2);
  for (const artist of ['Pam Beesly', 'Jim Halpert', '']) {
    image = run(image, ['creator', artist]);
    assert.equal(image.readUInt16LE(2), 0x4f52);
    const start = image.readUInt32LE(4);
    const tags = new Map();
    for (let i = 0; i < image.readUInt16LE(start); i++) {
      const entry = start + 2 + i * 12;
      const offset = image.readUInt32LE(entry + 8);
      tags.set(image.readUInt16LE(entry), image.toString('ascii', offset, image.indexOf(0, offset)));
    }
    assert.equal(tags.get(0x110), 'Model');
    assert.equal(tags.get(0x13b) ?? '', artist);
  }
});

test('CR3 exposes the EXIF directory and rejects edits', () => {
  function box(name, ...payload) {
    const data = Buffer.concat([Buffer.alloc(4), Buffer.from(name), ...payload]);
    data.writeUInt32BE(data.length);
    return data;
  }
  const uuid = Buffer.from('85c0b687820f11e08111f4ce462b6a48', 'hex');
  const cr3 = Buffer.concat([box('ftyp', Buffer.from('crx \0\0\0\x01crx isom')),
    box('moov', box('uuid', uuid, box('CMT1', directory)))]);
  assert.ok(run(cr3).includes('Model'));
  assert.throws(() => run(cr3, ['creator', 'Pam']), /CR3/);
});

test('JPEG edits preserve the scan and unrelated XMP data', () => {
  const xmp = Buffer.from('http://ns.adobe.com/xap/1.0/\0<x:xmpmeta xmlns:x="adobe:ns:meta/"/>');
  const header = Buffer.from([0xff, 0xd8, 0xff, 0xe1, 0, xmp.length + 2]);
  const scan = Buffer.from('ffda0008010100003f003fffd9', 'hex');
  const jpeg = Buffer.concat([header, xmp, scan]);
  const edited = run(jpeg, ['creator', 'Pam Beesly', 'coordinates', '41.5,-75.25']);

  assert.ok(edited.includes('Pam Beesly'));
  const cleared = run(edited, ['creator', '', 'coordinates', '']);
  assert.ok(!cleared.includes('Pam Beesly'));
  for (const result of [edited, cleared]) {
    assert.ok(result.includes(xmp));
    assert.deepEqual(result.subarray(-scan.length), scan);
  }
});

test('invalid input fails without returning an edited image', () => {
  assert.throws(() => run(directory, ['unknown_field', 'value']), /Unsupported EXIF field/);
  assert.throws(() => run(directory, ['creator']), /Missing image value/);
  assert.throws(() => run(directory), /Invalid CR3 header/);
});
