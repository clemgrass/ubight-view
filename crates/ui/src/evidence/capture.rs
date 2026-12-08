//! Guarda las capturas como PNG en una carpeta.

use std::fs::{self, File};
use std::io::{BufWriter, Write};
use std::path::PathBuf;

use anyhow::{Context, Result, bail};

use super::runner::{Image, Sink};

/// La carpeta de las capturas, relativa a donde se corre la app (AGENTS.md).
pub const DIR: &str = ".tmp/evidencia";

/// Escribe `image` como PNG RGBA de 8 bits.
pub fn encode(image: &Image, out: impl Write) -> Result<()> {
    let Image {
        width,
        height,
        ref rgba,
    } = *image;
    let expected = u64::from(width) * u64::from(height) * 4;
    if rgba.len() as u64 != expected {
        bail!(
            "la captura de {width}x{height} no trae {expected} bytes, trae {}",
            rgba.len()
        );
    }
    let mut encoder = png::Encoder::new(out, width, height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder
        .write_header()
        .context("no se pudo escribir el PNG")?;
    writer
        .write_image_data(rgba)
        .context("no se pudo escribir el PNG")?;
    writer.finish().context("no se pudo escribir el PNG")
}

/// Guarda cada captura como `DIR/nombre.png`.
#[derive(Debug)]
pub struct DirSink {
    dir: PathBuf,
}

impl DirSink {
    /// Crea la carpeta si no existe.
    pub fn create(dir: impl Into<PathBuf>) -> Result<Self> {
        let dir = dir.into();
        fs::create_dir_all(&dir)
            .with_context(|| format!("no se pudo crear la carpeta {}", dir.display()))?;
        Ok(Self { dir })
    }
}

impl Sink for DirSink {
    fn save(&mut self, name: &str, image: &Image) -> Result<()> {
        let path = self.dir.join(format!("{name}.png"));
        let file =
            File::create(&path).with_context(|| format!("no se pudo crear {}", path.display()))?;
        let mut out = BufWriter::new(file);
        encode(image, &mut out)?;
        out.flush()
            .with_context(|| format!("no se pudo escribir {}", path.display()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn decode(bytes: &[u8]) -> Image {
        let decoder = png::Decoder::new(std::io::Cursor::new(bytes));
        let mut reader = decoder.read_info().unwrap_or_else(|e| unreachable!("{e}"));
        let size = reader.output_buffer_size().unwrap_or_default();
        let mut rgba = vec![0; size];
        let info = reader
            .next_frame(&mut rgba)
            .unwrap_or_else(|e| unreachable!("{e}"));
        assert_eq!(info.color_type, png::ColorType::Rgba);
        assert_eq!(info.bit_depth, png::BitDepth::Eight);
        rgba.truncate(info.buffer_size());
        Image {
            width: info.width,
            height: info.height,
            rgba,
        }
    }

    #[test]
    fn png_round_trip_keeps_pixels() {
        let image = Image {
            width: 2,
            height: 2,
            rgba: vec![
                255, 0, 0, 255, 0, 255, 0, 255, //
                0, 0, 255, 255, 10, 20, 30, 0,
            ],
        };
        let mut bytes = Vec::new();
        encode(&image, &mut bytes).unwrap_or_else(|e| unreachable!("{e:#}"));
        assert_eq!(decode(&bytes), image);
    }

    #[test]
    fn one_pixel_image_is_valid() {
        let image = Image {
            width: 1,
            height: 1,
            rgba: vec![1, 2, 3, 4],
        };
        let mut bytes = Vec::new();
        encode(&image, &mut bytes).unwrap_or_else(|e| unreachable!("{e:#}"));
        assert_eq!(decode(&bytes), image);
    }

    #[test]
    fn rejects_buffer_that_does_not_match_the_size() {
        let image = Image {
            width: 2,
            height: 2,
            rgba: vec![0; 4],
        };
        let error = encode(&image, Vec::new()).err().map(|e| format!("{e:#}"));
        assert_eq!(
            error.as_deref(),
            Some("la captura de 2x2 no trae 16 bytes, trae 4")
        );
    }
}
