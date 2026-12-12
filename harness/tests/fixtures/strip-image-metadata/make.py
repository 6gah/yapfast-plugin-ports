#!/usr/bin/env python3
"""Makes the small test pictures strip_image_metadata.rs reads: each carries location, camera
details, a date, XMP and text, over a picture of 48x32 pixels that is easy to compare.

    python3 -I make.py        # needs Pillow; run once, the results are committed
"""
import io
import pathlib
import struct

from PIL import Image, ImageDraw, PngImagePlugin

HERE = pathlib.Path(__file__).resolve().parent


def picture():
    image = Image.new("RGB", (48, 32), (30, 60, 120))
    draw = ImageDraw.Draw(image)
    draw.rectangle([4, 4, 20, 20], fill=(250, 200, 40))
    draw.ellipse([24, 8, 44, 28], fill=(200, 40, 60))
    return image


def exif():
    exif = Image.Exif()
    exif[0x010F] = "Acme Camera Co"
    exif[0x0110] = "Model Nine"
    exif[0x0112] = 6
    exif[0x0132] = "2026:11:30 12:34:56"
    ifd = exif.get_ifd(0x8769)
    ifd[0x9003] = "2026:11:30 12:34:56"
    gps = exif.get_ifd(0x8825)
    gps[1] = "N"
    gps[2] = (51.0, 30.0, 26.0)
    gps[3] = "W"
    gps[4] = (0.0, 7.0, 39.0)
    return exif


XMP = (
    b'<?xpacket begin="\xef\xbb\xbf" id="W5M0MpCehiHzreSzNTczkc9d"?>'
    b'<x:xmpmeta xmlns:x="adobe:ns:meta/"><rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#">'
    b'<rdf:Description xmlns:exif="http://ns.adobe.com/exif/1.0/" xmlns:xmp="http://ns.adobe.com/xap/1.0/" '
    b'exif:GPSLatitude="51,30.43N" exif:GPSLongitude="0,7.65W" xmp:Rating="5" xmp:CreatorTool="Phone Camera 9"/>'
    b'</rdf:RDF></x:xmpmeta><?xpacket end="w"?>'
)


def iptc():
    data = b""
    for dataset, text in [(5, b"Holiday"), (90, b"London"), (101, b"United Kingdom"), (80, b"Ann Example")]:
        data += b"\x1c\x02" + bytes([dataset]) + struct.pack(">H", len(text)) + text
    block = b"8BIM\x04\x04\x00\x00" + struct.pack(">I", len(data)) + data
    if len(data) % 2:
        block += b"\x00"
    return b"Photoshop 3.0\x00" + block


def segment(code, body):
    return b"\xff" + bytes([code]) + struct.pack(">H", len(body) + 2) + body


def jpeg():
    out = io.BytesIO()
    picture().save(out, "JPEG", quality=90, exif=exif(), comment=b"shot at my flat")
    data = out.getvalue()
    # Add XMP, IPTC after the first segment (JFIF or EXIF), and a trailing blob after the end.
    at = 2
    while data[at] == 0xFF and data[at + 1] in (0xE0, 0xE1):
        at += 2 + struct.unpack(">H", data[at + 2:at + 4])[0]
    data = (
        data[:at]
        + segment(0xE1, b"http://ns.adobe.com/xap/1.0/\x00" + XMP)
        + segment(0xED, iptc())
        + data[at:]
    )
    return data + b"\x00MOTIONPHOTO-VIDEO-BYTES" * 4


def png():
    info = PngImagePlugin.PngInfo()
    info.add_text("parameters", "a cat, masterpiece, seed 1234")
    info.add_itxt("XML:com.adobe.xmp", XMP.decode("latin-1"))
    out = io.BytesIO()
    picture().save(out, "PNG", pnginfo=info, exif=exif())
    data = out.getvalue()
    # A tIME chunk before IEND, and an unknown private chunk.
    def chunk(kind, body):
        return struct.pack(">I", len(body)) + kind + body + struct.pack(">I", __import__("zlib").crc32(kind + body))
    at = data.rindex(b"IEND") - 4
    return data[:at] + chunk(b"tIME", struct.pack(">HBBBBB", 2026, 11, 30, 12, 34, 56)) + chunk(b"caBX", b"content credentials") + data[at:]


def webp():
    out = io.BytesIO()
    picture().save(out, "WEBP", lossless=True, exif=exif(), xmp=XMP)
    return out.getvalue()


def gif():
    out = io.BytesIO()
    picture().convert("P").save(out, "GIF", comment=b"drawn on my laptop")
    return out.getvalue()


for name, data in [("photo.jpg", jpeg()), ("shot.png", png()), ("pic.webp", webp()), ("anim.gif", gif())]:
    (HERE / name).write_bytes(data)
    print(name, len(data))
