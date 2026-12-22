use super::*;
use crate::detector::Word;
use std::{
    io::Write,
    process::{Command, Stdio},
};

impl OcrProvider for Local {
    fn recognize(&self, image: &RgbaImage) -> Result<Vec<OcrLine>, String> {
        let mut child = Command::new("tesseract")
            .args(["stdin", "stdout", "--psm", "6", "tsv"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|_| "Install Tesseract and English language data to scan locally")?;
        // Stream a PGM to stdin. No temporary screenshot is created.
        let mut input = child.stdin.take().unwrap();
        let sent = writeln!(input, "P5\n{} {}\n255", image.width(), image.height())
            .and_then(|_| input.write_all(&image::imageops::grayscale(image)));
        drop(input);
        let out = child
            .wait_with_output()
            .map_err(|_| "Tesseract did not finish")?;
        if !out.status.success() || sent.is_err() {
            return Err("Tesseract OCR failed".into());
        }
        let mut lines: Vec<OcrLine> = vec![];
        for row in String::from_utf8_lossy(&out.stdout).lines() {
            let c: Vec<_> = row.splitn(12, '\t').collect();
            if c.len() != 12 {
                continue;
            }
            if c[0] == "4" {
                lines.push(vec![])
            }
            if c[0] == "5" && !c[11].is_empty() {
                let num = |i: usize| c[i].parse::<f32>().map_err(|_| "Invalid OCR output");
                lines.last_mut().ok_or("Missing line")?.push(Word {
                    text: c[11].to_owned(),
                    x: num(6)?,
                    y: num(7)?,
                    width: num(8)?,
                    height: num(9)?,
                })
            }
        }
        Ok(lines)
    }
}
