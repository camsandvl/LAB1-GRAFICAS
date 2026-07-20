// Lab 1 - Graficas por Computadora
// Algoritmo de relleno de poligonos (scanline, regla par-impar) para
// poligonos de mas de 4 vertices, incluyendo un poligono con un agujero.
// Sin dependencias externas: el PNG se escribe a mano (deflate "stored").

use std::fs::File;
use std::io::Write;

const WIDTH: i32 = 800;
const HEIGHT: i32 = 450;

type Point = (i32, i32);
type Color = (u8, u8, u8);

struct Canvas {
    pixels: Vec<u8>,
}

impl Canvas {
    fn new(color: Color) -> Self {
        let mut pixels = Vec::with_capacity((WIDTH * HEIGHT * 3) as usize);
        for _ in 0..(WIDTH * HEIGHT) {
            pixels.push(color.0);
            pixels.push(color.1);
            pixels.push(color.2);
        }
        Canvas { pixels }
    }

    fn set_pixel(&mut self, x: i32, y: i32, color: Color) {
        if x < 0 || x >= WIDTH || y < 0 || y >= HEIGHT {
            return;
        }
        let i = ((y * WIDTH + x) * 3) as usize;
        self.pixels[i] = color.0;
        self.pixels[i + 1] = color.1;
        self.pixels[i + 2] = color.2;
    }

    fn draw_line(&mut self, p0: Point, p1: Point, color: Color) {
        let (mut x0, mut y0) = p0;
        let (x1, y1) = p1;
        let dx = (x1 - x0).abs();
        let dy = -(y1 - y0).abs();
        let sx = if x0 < x1 { 1 } else { -1 };
        let sy = if y0 < y1 { 1 } else { -1 };
        let mut err = dx + dy;
        loop {
            self.set_pixel(x0, y0, color);
            if x0 == x1 && y0 == y1 {
                break;
            }
            let e2 = 2 * err;
            if e2 >= dy {
                err += dy;
                x0 += sx;
            }
            if e2 <= dx {
                err += dx;
                y0 += sy;
            }
        }
    }

    fn draw_polygon_outline(&mut self, points: &[Point], color: Color) {
        let n = points.len();
        for i in 0..n {
            self.draw_line(points[i], points[(i + 1) % n], color);
        }
    }
}

fn edges_of(points: &[Point]) -> Vec<(f64, f64, f64, f64)> {
    let n = points.len();
    let mut edges = Vec::new();
    for i in 0..n {
        let (x1, y1) = points[i];
        let (x2, y2) = points[(i + 1) % n];
        if y1 != y2 {
            edges.push((x1 as f64, y1 as f64, x2 as f64, y2 as f64));
        }
    }
    edges
}

/// Rellena con scanline usando la regla par-impar sobre el conjunto
/// combinado de aristas de uno o mas poligonos (permite agujeros: el
/// segundo poligono de la lista actua como recorte del primero).
fn fill_polygons_evenodd(canvas: &mut Canvas, polygons: &[&[Point]], color: Color) {
    let mut edges = Vec::new();
    for points in polygons {
        edges.extend(edges_of(points));
    }
    if edges.is_empty() {
        return;
    }

    let ymin = edges
        .iter()
        .map(|e| e.1.min(e.3))
        .fold(f64::INFINITY, f64::min)
        .max(0.0) as i32;
    let ymax = edges
        .iter()
        .map(|e| e.1.max(e.3))
        .fold(f64::NEG_INFINITY, f64::max)
        .min((HEIGHT - 1) as f64) as i32;

    for y in ymin..=ymax {
        let yf = y as f64;
        let mut xs: Vec<f64> = Vec::new();
        for &(x1, y1, x2, y2) in &edges {
            let (lo, hi) = if y1 < y2 { (y1, y2) } else { (y2, y1) };
            if lo <= yf && yf < hi {
                let t = (yf - y1) / (y2 - y1);
                xs.push(x1 + t * (x2 - x1));
            }
        }
        xs.sort_by(|a, b| a.partial_cmp(b).unwrap());
        let mut i = 0;
        while i + 1 < xs.len() {
            let x_start = xs[i].round() as i32;
            let x_end = xs[i + 1].round() as i32;
            for x in x_start..=x_end {
                canvas.set_pixel(x, y, color);
            }
            i += 2;
        }
    }
}

// ---------------------------------------------------------------------------
// Escritura de PNG sin dependencias externas
// ---------------------------------------------------------------------------

fn crc32(data: &[u8]) -> u32 {
    let mut crc: u32 = 0xFFFFFFFF;
    for &byte in data {
        crc ^= byte as u32;
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xEDB88320 & mask);
        }
    }
    !crc
}

fn adler32(data: &[u8]) -> u32 {
    let mut a: u32 = 1;
    let mut b: u32 = 0;
    for &byte in data {
        a = (a + byte as u32) % 65521;
        b = (b + a) % 65521;
    }
    (b << 16) | a
}

fn zlib_stored(data: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    out.push(0x78);
    out.push(0x01);

    let mut i = 0;
    let chunk_size = 65535usize;
    while i < data.len() || (i == 0 && data.is_empty()) {
        let end = (i + chunk_size).min(data.len());
        let is_last = end == data.len();
        let chunk = &data[i..end];
        out.push(if is_last { 1 } else { 0 });
        let len = chunk.len() as u16;
        out.extend_from_slice(&len.to_le_bytes());
        out.extend_from_slice(&(!len).to_le_bytes());
        out.extend_from_slice(chunk);
        i = end;
        if data.is_empty() {
            break;
        }
    }

    out.extend_from_slice(&adler32(data).to_be_bytes());
    out
}

fn write_chunk(out: &mut Vec<u8>, tag: &[u8; 4], data: &[u8]) {
    out.extend_from_slice(&(data.len() as u32).to_be_bytes());
    let mut tagged = tag.to_vec();
    tagged.extend_from_slice(data);
    out.extend_from_slice(&tagged);
    out.extend_from_slice(&crc32(&tagged).to_be_bytes());
}

fn write_png(path: &str, canvas: &Canvas) -> std::io::Result<()> {
    let mut raw = Vec::with_capacity(((WIDTH * 3 + 1) * HEIGHT) as usize);
    for y in 0..HEIGHT {
        raw.push(0); // filtro "None" por fila
        let start = (y * WIDTH * 3) as usize;
        let end = start + (WIDTH * 3) as usize;
        raw.extend_from_slice(&canvas.pixels[start..end]);
    }

    let mut ihdr = Vec::new();
    ihdr.extend_from_slice(&(WIDTH as u32).to_be_bytes());
    ihdr.extend_from_slice(&(HEIGHT as u32).to_be_bytes());
    ihdr.extend_from_slice(&[8, 2, 0, 0, 0]); // bit depth, color type RGB, resto 0

    let idat = zlib_stored(&raw);

    let mut out = Vec::new();
    out.extend_from_slice(b"\x89PNG\r\n\x1a\n");
    write_chunk(&mut out, b"IHDR", &ihdr);
    write_chunk(&mut out, b"IDAT", &idat);
    write_chunk(&mut out, b"IEND", &[]);

    let mut f = File::create(path)?;
    f.write_all(&out)
}

// ---------------------------------------------------------------------------
// Datos de los poligonos
// ---------------------------------------------------------------------------

fn main() -> std::io::Result<()> {
    let poligono1: Vec<Point> = vec![
        (165, 380), (185, 360), (180, 330), (207, 345), (233, 330),
        (230, 360), (250, 380), (220, 385), (205, 410), (193, 383),
    ];

    let poligono2: Vec<Point> = vec![(321, 335), (288, 286), (339, 251), (374, 302)];

    let poligono3: Vec<Point> = vec![(377, 249), (411, 197), (436, 249)];

    let poligono4: Vec<Point> = vec![
        (413, 177), (448, 159), (502, 88), (553, 53), (535, 36),
        (676, 37), (660, 52), (750, 145), (761, 179), (672, 192),
        (659, 214), (615, 214), (632, 230), (580, 230), (597, 215),
        (552, 214), (517, 144), (466, 180),
    ];

    // Agujero en poligono4, no debe pintarse.
    let poligono5: Vec<Point> = vec![(682, 175), (708, 120), (735, 148), (739, 170)];

    let color_linea: Color = (0, 0, 0);

    let mut canvas = Canvas::new((255, 255, 255));

    for (points, fill_color) in [
        (&poligono1, (241, 196, 15)),  // amarillo
        (&poligono2, (52, 152, 219)),  // azul
        (&poligono3, (231, 76, 60)),   // rojo
    ] {
        fill_polygons_evenodd(&mut canvas, &[points], fill_color);
        canvas.draw_polygon_outline(points, color_linea);
    }

    // Poligono 4 con el agujero del poligono 5 (regla par-impar).
    fill_polygons_evenodd(&mut canvas, &[&poligono4, &poligono5], (46, 204, 113));
    canvas.draw_polygon_outline(&poligono4, color_linea);
    canvas.draw_polygon_outline(&poligono5, color_linea);

    write_png("out.png", &canvas)?;
    println!("out.png generado");
    Ok(())
}
