// Parsing runs on the session's file worker. Never execute a file to preview it.
use anyhow::{Context, Result, ensure};
use encoding_rs::WINDOWS_1252;
use gpui::RenderImage;
use image::{AnimationDecoder, Frame, ImageReader, RgbaImage};
use resvg::{tiny_skia, usvg};
use std::{
    io::{Cursor, Read},
    path::Path,
    sync::Arc,
};
pub const MAX_READ: usize = 64 << 20;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Encoding {
    Utf8,
    Bom,
    Le,
    Be,
    Latin,
}
impl Encoding {
    pub fn label(self) -> &'static str {
        match self {
            Self::Utf8 => "UTF-8",
            Self::Bom => "UTF-8 BOM",
            Self::Le => "UTF-16 LE",
            Self::Be => "UTF-16 BE",
            Self::Latin => "Windows-1252",
        }
    }
    pub fn encode(self, s: &str) -> Option<Vec<u8>> {
        match self {
            Self::Utf8 => Some(s.as_bytes().to_vec()),
            Self::Bom => Some([b"\xef\xbb\xbf".as_slice(), s.as_bytes()].concat()),
            Self::Le | Self::Be => Some(
                std::iter::once(0xfeff)
                    .chain(s.encode_utf16())
                    .flat_map(|c| {
                        if self == Self::Le {
                            c.to_le_bytes()
                        } else {
                            c.to_be_bytes()
                        }
                    })
                    .collect(),
            ),
            Self::Latin => {
                let (bytes, _, bad) = WINDOWS_1252.encode(s);
                (!bad).then(|| bytes.into_owned())
            }
        }
    }
}
fn decode(b: &[u8]) -> Option<(String, Encoding)> {
    use Encoding::*;
    let (s, enc) = if b.starts_with(b"\xff\xfe") || b.starts_with(b"\xfe\xff") {
        if b.len() % 2 != 0 {
            return None;
        }
        let le = b[0] == 255;
        let v = b[2..]
            .chunks_exact(2)
            .map(|a| {
                if le {
                    u16::from_le_bytes([a[0], a[1]])
                } else {
                    u16::from_be_bytes([a[0], a[1]])
                }
            })
            .collect::<Vec<_>>();
        (String::from_utf16(&v).ok()?, if le { Le } else { Be })
    } else if b.contains(&0) {
        return None;
    } else if let Some(body) = b.strip_prefix(b"\xef\xbb\xbf") {
        (std::str::from_utf8(body).ok()?.to_string(), Bom)
    } else if let Ok(s) = std::str::from_utf8(b) {
        (s.to_owned(), Utf8)
    } else {
        let (s, bad) = WINDOWS_1252.decode_without_bom_handling(b);
        if bad
            || s.chars().filter(|c| !c.is_ascii()).count() * 2 > b.len()
            || Latin.encode(&s)?.as_slice() != b
        {
            return None;
        }
        (s.into_owned(), Latin)
    };
    if s.chars()
        .any(|c| c.is_control() && !matches!(c, '\n' | '\r' | '\t' | '\x0c' | '\x1b'))
    {
        return None;
    }
    Some((s, enc))
}
pub fn ext(path: &str) -> String {
    Path::new(path)
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase()
}
pub fn external(path: &str) -> Option<&'static str> {
    match ext(path).as_str() {
        "mp3" | "ogg" | "opus" | "m4a" | "aac" | "wav" | "flac" | "wma" | "aiff" => Some("Audio"),
        "mp4" | "m4v" | "webm" | "mkv" | "avi" | "mov" | "wmv" | "mpeg" | "mpg" => Some("Video"),
        "pdf" => Some("PDF document"),
        "docx" | "xlsx" | "pptx" | "odt" | "ods" | "odp" | "doc" | "xls" | "ppt" | "rtf"
        | "epub" => Some("Document"),
        "zip" | "rar" | "7z" | "gz" | "tar" | "bz2" | "xz" => Some("Archive"),
        _ => None,
    }
}

#[derive(Clone, Debug)]
pub struct Picture {
    pub pixels: Arc<RenderImage>,
    pub width: u32,
    pub height: u32,
}
fn bgra(mut rgba: RgbaImage) -> RgbaImage {
    for p in rgba.chunks_exact_mut(4) {
        p.swap(0, 2)
    }
    rgba
}
fn check_dimensions(w: u32, h: u32) -> Result<()> {
    ensure!(
        w > 0 && h > 0 && u64::from(w) * u64::from(h) <= 32_000_000 && w <= 16384 && h <= 16384,
        "Image dimensions exceed preview limit"
    );
    Ok(())
}
pub fn picture(b: &[u8], svg: bool, animated: bool) -> Result<Picture> {
    let mut frames = Vec::new();
    let (width, height) = if svg {
        ensure!(b.len() <= 4 << 20, "SVG exceeds 4 MiB");
        let mut opts = usvg::Options::default();
        opts.image_href_resolver.resolve_string = Box::new(|_, _| None);
        opts.image_href_resolver.resolve_data = Box::new(|_, _, _| None);
        opts.fontdb_mut()
            .load_font_data(include_bytes!("../assets/Inter-Regular.otf").to_vec());
        opts.font_family = "Inter".into();
        let tree = usvg::Tree::from_str(std::str::from_utf8(b)?, &opts)?;
        let sz = tree.size().to_int_size();
        let (w, h) = (sz.width(), sz.height());
        check_dimensions(w, h)?;
        let scale = if animated {
            (1536. / w.max(h) as f32).clamp(0.01, 4.)
        } else {
            (4096. / w.max(h) as f32).min(1.)
        };
        let raster_w = ((w as f32 * scale).round() as u32).max(1);
        let raster_h = ((h as f32 * scale).round() as u32).max(1);
        let mut pix = tiny_skia::Pixmap::new(raster_w, raster_h).context("Invalid SVG size")?;
        resvg::render(
            &tree,
            tiny_skia::Transform::from_scale(scale, scale),
            &mut pix.as_mut(),
        );
        let mut buf =
            RgbaImage::from_raw(raster_w, raster_h, pix.take()).context("Invalid pixel data")?;
        for p in buf.chunks_exact_mut(4) {
            let a = p[3];
            if a > 0 && a < 255 {
                for c in &mut p[..3] {
                    *c = ((u16::from(*c) * 255 / u16::from(a)).min(255)) as u8
                }
            }
        }
        frames.push(Frame::new(bgra(buf)));
        (w, h)
    } else {
        let fmt = image::guess_format(b)?;
        let (w, h) = ImageReader::with_format(Cursor::new(b), fmt).into_dimensions()?;
        check_dimensions(w, h)?;
        if animated && fmt == image::ImageFormat::Gif {
            let decoder = image::codecs::gif::GifDecoder::new(Cursor::new(b))?;
            let max = (32_000_000 / (w * h)).clamp(1, 400);
            for frame in decoder.into_frames().take(max as usize) {
                let f = frame?;
                let delay = f.delay();
                frames.push(Frame::from_parts(bgra(f.into_buffer()), 0, 0, delay))
            }
        } else {
            let mut r = ImageReader::with_format(Cursor::new(b), fmt);
            let mut limits = image::Limits::default();
            limits.max_alloc = Some(192 << 20);
            r.limits(limits);
            let mut data = r.decode()?;
            if w > 4096 || h > 4096 {
                data = data.thumbnail(4096, 4096)
            }
            frames.push(Frame::new(bgra(data.into_rgba8())));
        }
        (w, h)
    };
    ensure!(!frames.is_empty(), "Empty image");
    Ok(Picture {
        pixels: Arc::new(RenderImage::new(frames)),
        width,
        height,
    })
}

#[derive(Debug)]
pub enum View {
    Source,
    Image,
    Lines,
    Hex,
    Media,
}
pub struct Prepared {
    pub view: View,
    pub image: Option<Picture>,
    pub text: String,
    pub encoding: Option<Encoding>,
    pub lines: Vec<String>,
    pub label: String,
    pub partial: bool,
    pub page: u32,
    pub pages: u32,
}
impl Prepared {
    pub fn new(path: &str, b: &[u8], partial: bool) -> Self {
        let svg = ext(path) == "svg" || b.starts_with(b"<svg");
        let mut a = Self {
            view: View::Hex,
            image: None,
            text: String::new(),
            encoding: None,
            lines: vec![],
            label: external(path).unwrap_or("Binary").into(),
            partial,
            page: 0,
            pages: 0,
        };
        if !partial && (svg || image::guess_format(b).is_ok()) {
            if let Ok(im) = picture(b, svg, true) {
                a.label = format!("{} × {}", im.width, im.height);
                a.view = View::Image;
                a.image = Some(im);
                if !svg {
                    return a;
                }
            }
        }
        if matches!(external(path), Some("Audio" | "Video"))
            && (b.contains(&0) || std::str::from_utf8(b).is_err())
        {
            a.view = View::Media;
            return a;
        }
        if b.starts_with(b"PK\x03\x04") || b.starts_with(b"PK\x05\x06") {
            if let Some((name, lines)) = archive(b) {
                a.view = View::Lines;
                a.label = name;
                a.lines = lines
            }
            return a;
        }
        if b.starts_with(b"%PDF-") {
            if !partial && let Ok((img, pages)) = pdf_page(b, 0) {
                a.pages = pages;
                a.image = Some(img);
                a.view = View::Image;
                a.label = "PDF".into();
            }
            return a;
        }
        if b.starts_with(b"\x1f\x8b") {
            return a;
        }
        if let Some((s, enc)) = decode(b) {
            if b.len() <= crate::files::LIMIT && !partial && s.lines().all(|l| l.len() <= 200_000) {
                a.encoding = Some(enc);
                a.text = s;
                if a.image.is_none() {
                    a.view = View::Source;
                }
            } else {
                a.label = format!("{} · Read only", enc.label());
                a.view = View::Lines;
                let mut n = 0;
                for l in s.lines() {
                    if n >= 750_000 {
                        a.partial = true;
                        break;
                    }
                    let mut rest = l;
                    while !rest.is_empty() {
                        let mut at = 4096.min(rest.len());
                        while !rest.is_char_boundary(at) {
                            at -= 1
                        }
                        a.lines.push(rest[..at].to_owned());
                        rest = &rest[at..];
                        n += 1
                    }
                    if l.is_empty() {
                        a.lines.push(String::new());
                        n += 1
                    }
                }
            }
        }
        a
    }
}
pub fn hex(b: &[u8], row: usize) -> String {
    use std::fmt::Write;
    let start = row * 16;
    let mut s = format!("{start:08X}    ");
    let data = b.get(start..).unwrap_or_default().iter().take(16);
    for (i, v) in data.clone().enumerate() {
        if i == 8 {
            s.push(' ')
        }
        let _ = write!(s, "{v:02X} ");
    }
    format!(
        "{s:<63} {}",
        data.map(|&v| if v.is_ascii_graphic() { v as char } else { '.' })
            .collect::<String>()
    )
}
// Central directory only. No paths are extracted. For Office documents we read bounded XML text.
fn u16at(b: &[u8], n: usize) -> Option<usize> {
    Some(u16::from_le_bytes(b.get(n..n + 2)?.try_into().ok()?) as usize)
}
fn u32at(b: &[u8], n: usize) -> Option<usize> {
    Some(u32::from_le_bytes(b.get(n..n + 4)?.try_into().ok()?) as usize)
}
fn archive(b: &[u8]) -> Option<(String, Vec<String>)> {
    let end = b.windows(4).rposition(|m| m == b"PK\x05\x06")?;
    let count = u16at(b, end + 10)?;
    let mut idx = u32at(b, end + 16)?;
    let mut listing = vec!["         Bytes    Path".into()];
    let mut doc = vec![];
    let mut budget = 8 << 20;
    for _ in 0..count.min(20000) {
        if b.get(idx..idx + 4)? != b"PK\x01\x02" {
            return None;
        }
        let n = u16at(b, idx + 28)?;
        let raw = u32at(b, idx + 24)?;
        let name = String::from_utf8_lossy(b.get(idx + 46..idx + 46 + n)?);
        listing.push(format!("{raw:>14}    {name}"));
        if budget > 0
            && (matches!(
                name.as_ref(),
                "word/document.xml" | "content.xml" | "xl/sharedStrings.xml"
            ) || name.starts_with("ppt/slides/slide") && name.ends_with(".xml")
                || name.starts_with("xl/worksheets/sheet") && name.ends_with(".xml"))
        {
            let off = u32at(b, idx + 42)?;
            let start = off + 30 + u16at(b, off + 26)? + u16at(b, off + 28)?;
            let bytes = b.get(start..start + u32at(b, idx + 20)?)?;
            let mut buf = vec![];
            let reader: Box<dyn Read> = match u16at(b, idx + 10)? {
                0 => Box::new(bytes),
                8 => Box::new(flate2::read::DeflateDecoder::new(bytes)),
                _ => return None,
            };
            reader.take(budget).read_to_end(&mut buf).ok()?;
            budget -= buf.len() as u64;
            let mut xml = quick_xml::Reader::from_reader(&buf[..]);
            let mut line = String::new();
            use quick_xml::events::Event;
            loop {
                match xml.read_event() {
                    Ok(Event::Text(t)) => {
                        if let Ok(v) = t.unescape() {
                            line.push_str(&v)
                        }
                    }
                    Ok(Event::End(t))
                        if matches!(t.local_name().as_ref(), b"p" | b"si" | b"row" | b"tr")
                            || line.len() > 2000 =>
                    {
                        if !line.trim().is_empty() {
                            doc.push(std::mem::take(&mut line))
                        }
                    }
                    Ok(Event::End(t)) if matches!(t.local_name().as_ref(), b"c" | b"tc") => {
                        line.push_str("   ")
                    }
                    Err(_) | Ok(Event::Eof) => break,
                    _ => {}
                }
            }
            if !line.trim().is_empty() {
                doc.push(line)
            }
        }
        idx += 46 + n + u16at(b, idx + 30)? + u16at(b, idx + 32)?;
    }
    if !doc.is_empty() {
        Some(("Document · Text extract".into(), doc))
    } else {
        Some((
            format!("ZIP · {} of {count} entries", listing.len() - 1),
            listing,
        ))
    }
}

/// WinRT renders one page at a time on a worker thread without temporary PDF files.
#[cfg(windows)]
pub fn pdf_page(bytes: &[u8], index: u32) -> Result<(Picture, u32)> {
    use windows::{
        Data::Pdf::{PdfDocument, PdfPageRenderOptions},
        Storage::Streams::{
            Buffer, DataReader, DataWriter, InMemoryRandomAccessStream, InputStreamOptions,
        },
        Win32::System::WinRT::{RO_INIT_MULTITHREADED, RoInitialize, RoUninitialize},
    };
    struct Apartment;
    impl Drop for Apartment {
        fn drop(&mut self) {
            unsafe { RoUninitialize() }
        }
    }
    // This scope stays on the calling background thread, including the blocking WinRT waits.
    unsafe { RoInitialize(RO_INIT_MULTITHREADED)? }
    let _apartment = Apartment;
    let writer = DataWriter::new()?;
    writer.WriteBytes(bytes)?;
    let input = InMemoryRandomAccessStream::new()?;
    let n = input.WriteAsync(&writer.DetachBuffer()?)?.get()?;
    ensure!(n as usize == bytes.len(), "Incomplete PDF");
    input.Seek(0)?;
    let doc = PdfDocument::LoadFromStreamAsync(&input)?.get()?;
    let count = doc.PageCount()?;
    ensure!(index < count, "Page out of range");
    let page = doc.GetPage(index)?;
    let options = PdfPageRenderOptions::new()?;
    let size = page.Size()?;
    let scale = 1920. / size.Width.max(size.Height).max(1.);
    options.SetDestinationWidth((size.Width * scale).max(1.) as u32)?;
    options.SetDestinationHeight((size.Height * scale).max(1.) as u32)?;
    let output = InMemoryRandomAccessStream::new()?;
    page.RenderWithOptionsToStreamAsync(&output, &options)?
        .get()?;
    page.Close()?;
    let len = output.Size()?;
    ensure!(len > 0 && len < 32 << 20, "Invalid page size");
    let len = len as u32;
    output.Seek(0)?;
    let buffer = output
        .ReadAsync(&Buffer::Create(len)?, len, InputStreamOptions::None)?
        .get()?;
    let mut png = vec![0; len as usize];
    DataReader::FromBuffer(&buffer)?.ReadBytes(&mut png)?;
    Ok((picture(&png, false, false)?, count))
}
#[cfg(not(windows))]
pub fn pdf_page(_bytes: &[u8], _index: u32) -> Result<(Picture, u32)> {
    anyhow::bail!("PDF rendering requires Windows")
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn unicode_roundtrip() {
        for codec in [Encoding::Utf8, Encoding::Bom, Encoding::Le, Encoding::Be] {
            let s = "Synora\r\nXin chào Việt Nam! 🚀\r\n";
            let b = codec.encode(s).unwrap();
            let a = Prepared::new("unknown.xyz", &b, false);
            assert!(matches!(a.view, View::Source));
            assert_eq!(a.encoding, Some(codec));
            assert_eq!(a.text, s);
            assert_eq!(a.encoding.unwrap().encode(&a.text).unwrap(), b);
        }
    }
    #[test]
    fn legacy_roundtrip_and_loss_prevention() {
        let a = Prepared::new("README", b"caf\xe9", false);
        assert_eq!(a.text, "café");
        assert_eq!(a.encoding, Some(Encoding::Latin));
        assert_eq!(Encoding::Latin.encode("fête").unwrap(), b"f\xeate");
        assert!(Encoding::Latin.encode("Tiếng Việt").is_none());
    }
    #[test]
    fn binary_immutable() {
        for b in [
            b"ab\0cd".as_slice(),
            b"\xff\xfe\x00",
            b"\x03\x04",
            b"PK\x03\x04\0\0",
            b"\xff\xfe\x00\xd8",
        ] {
            let a = Prepared::new("file.txt", b, false);
            assert!(matches!(a.view, View::Hex));
            assert!(a.encoding.is_none());
        }
        assert!(hex(b"\0abc\xef", 0).ends_with(".abc."));
        assert!(hex(&[9; 23], 1).starts_with("00000010"));
    }
    #[test]
    fn images_and_svg() {
        for fmt in [
            image::ImageFormat::Png,
            image::ImageFormat::Jpeg,
            image::ImageFormat::Gif,
            image::ImageFormat::WebP,
            image::ImageFormat::Bmp,
            image::ImageFormat::Tiff,
        ] {
            let mut bytes = Cursor::new(Vec::new());
            image::DynamicImage::new_rgb8(32, 17)
                .write_to(&mut bytes, fmt)
                .unwrap();
            let a = Prepared::new("no-extension", bytes.get_ref(), false);
            assert!(matches!(a.view, View::Image), "{fmt:?}");
            let im = a.image.unwrap();
            assert_eq!((im.width, im.height), (32, 17));
        }
        let a = Prepared::new("ICON.SVG", include_bytes!("../assets/synora.svg"), false);
        assert!(matches!(a.view, View::Image));
        assert!(a.encoding.is_some());
        assert!(a.text.contains("<svg"));
        assert!(picture(b"<svg width=\"100000\" height=\"30000\"/>", true, false).is_err());
        assert!(picture(b"not a png", false, false).is_err())
    }
    #[test]
    fn only_safe_associations() {
        for ext in [
            "cmd", "BAT", "com", "js", "exe", "url", "LNK", "vbs", "ps1", "msi", "dll", "scr",
            "hta",
        ] {
            assert_eq!(external(&format!("x.pdf.{ext}")), None)
        }
        assert_eq!(external("a.Pdf"), Some("PDF document"));
        assert!(matches!(
            Prepared::new("a.mp4", b"\0\0\0\x18ftyp", false).view,
            View::Media
        ));
        assert!(matches!(
            Prepared::new("a.wav", b"RIFF\0abc", false).view,
            View::Media
        ));
    }
    #[test]
    fn prefix_not_writable_and_long_line_virtualized() {
        for (data, partial) in [(b"short".to_vec(), true), (vec![b'a'; 250_000], false)] {
            let a = Prepared::new("log", &data, partial);
            assert!(a.encoding.is_none());
            assert!(matches!(a.view, View::Lines));
            assert_eq!(a.lines.concat().as_bytes(), data);
        }
    }
    fn stored(name: &str, text: &[u8]) -> Vec<u8> {
        let mut data = vec![0; 30];
        data[..4].copy_from_slice(b"PK\x03\x04");
        data[26..28].copy_from_slice(&(name.len() as u16).to_le_bytes());
        data.extend(name.as_bytes());
        data.extend(text);
        let idx = data.len() as u32;
        let mut dir = vec![0; 46];
        dir[..4].copy_from_slice(b"PK\x01\x02");
        dir[28..30].copy_from_slice(&(name.len() as u16).to_le_bytes());
        dir[20..24].copy_from_slice(&(text.len() as u32).to_le_bytes());
        dir[24..28].copy_from_slice(&(text.len() as u32).to_le_bytes());
        data.extend(dir);
        data.extend(name.as_bytes());
        let mut tail = vec![0; 22];
        tail[..4].copy_from_slice(b"PK\x05\x06");
        tail[10] = 1;
        tail[16..20].copy_from_slice(&idx.to_le_bytes());
        data.extend(tail);
        data
    }
    #[test]
    fn archives_never_extract_and_show_office_text() {
        let a = Prepared::new("x.zip", &stored("../file.txt", b"hello"), false);
        assert!(a.lines[1].ends_with("../file.txt"));
        let a = Prepared::new(
            "x.docx",
            &stored("word/document.xml", b"<w:p>A &amp; B</w:p>"),
            false,
        );
        assert_eq!(a.lines, vec!["A & B"]);
        let mut bad = stored("a", b"b");
        let n = bad.len();
        bad[n - 6..n - 2].fill(255);
        assert!(archive(&bad).is_none());
    }
}
