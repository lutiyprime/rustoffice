//! Таблицы ширин с огромными номерами символов. Файл меньше килобайта не
//! должен занимать всю память.

use std::time::{Duration, Instant};

use ro_codecs::Limits;
use ro_pdf_format::PdfFile;

const LOOK: &str = "<</Type/FontDescriptor/FontName/A/Flags 32/FontBBox[0 0 1 1]\
    /ItalicAngle 0/Ascent 1/Descent 0/CapHeight 1/StemV 1>>";

/// Страница с одной строкой. Шрифт - пятый объект, остальные идут за ним.
fn page(text: &str, fonts: &[String]) -> Vec<u8> {
    let content = format!("BT /F 12 Tf 20 20 Td {text} Tj ET");
    let head = [
        "<</Type/Catalog/Pages 2 0 R>>".to_owned(),
        "<</Type/Pages/Kids[3 0 R]/Count 1>>".to_owned(),
        "<</Type/Page/Parent 2 0 R/MediaBox[0 0 200 200]/Contents 4 0 R\
            /Resources<</Font<</F 5 0 R>>>>>>"
            .to_owned(),
        format!("<</Length {}>>stream\n{content}\nendstream", content.len()),
    ];
    let mut output = b"%PDF-1.7\n".to_vec();
    let size = head.len() + fonts.len() + 1;
    let mut table = format!("xref\n0 {size}\n0000000000 65535 f \n");
    for (index, body) in head.iter().chain(fonts).enumerate() {
        table.push_str(&format!("{:010} 00000 n \n", output.len()));
        output.extend_from_slice(format!("{} 0 obj{body}endobj\n", index + 1).as_bytes());
    }
    let start = output.len();
    let tail = format!("{table}trailer<</Size {size}/Root 1 0 R>>\nstartxref\n{start}\n%%EOF\n");
    output.extend_from_slice(tail.as_bytes());
    output
}

fn opens_quickly(name: &str, bytes: Vec<u8>) {
    let start = Instant::now();
    let (_, document) = PdfFile::open(bytes, Limits::default()).expect(name);
    assert_eq!(document.pages.len(), 1, "{name}");
    let spent = start.elapsed();
    assert!(spent < Duration::from_secs(5), "{name}: {spent:?}");
}

fn cid(widths: &str) -> Vec<u8> {
    let fonts = [
        "<</Type/Font/Subtype/Type0/BaseFont/A/Encoding/Identity-H/DescendantFonts[6 0 R]>>"
            .to_owned(),
        format!(
            "<</Type/Font/Subtype/CIDFontType2/BaseFont/A/CIDSystemInfo<</Registry(Adobe)\
             /Ordering(Identity)/Supplement 0>>{widths}/FontDescriptor 7 0 R>>"
        ),
        LOOK.to_owned(),
    ];
    page("<0041>", &fonts)
}

#[test]
fn cid_width_ranges_are_not_expanded() {
    opens_quickly("W", cid("/W[0 4294967295 500]"));
    opens_quickly("W2", cid("/W2[0 4294967295 500 0 0]"));
}

#[test]
fn first_character_beyond_one_byte_is_ignored() {
    let numbers = [
        ("4294967295", "4294967295"),
        ("4294967294", "4294967295"),
        ("50000000", "50000001"),
        ("0", "4294967295"),
        ("300", "200"),
    ];
    for subtype in ["TrueType", "Type1"] {
        for (first, last) in numbers {
            let font = format!(
                "<</Type/Font/Subtype/{subtype}/BaseFont/A/FirstChar {first}/LastChar {last}\
                 /Widths[500 500]/FontDescriptor 6 0 R>>"
            );
            let bytes = page("(Ab)", &[font, LOOK.to_owned()]);
            opens_quickly(&format!("{subtype} {first}"), bytes);
        }
    }
    let font = "<</Type/Font/Subtype/Type3/FontBBox[0 0 1 1]/FontMatrix[1 0 0 1 0 0]/CharProcs<<>>\
        /Encoding<</Differences[65/a]>>/FirstChar 4294967295/LastChar 4294967295/Widths[1]>>";
    opens_quickly("Type3", page("(Ab)", &[font.to_owned()]));
}
