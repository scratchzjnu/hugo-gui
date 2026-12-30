//! LAN preview helpers: QR codes for `--bind 0.0.0.0` previews and local IP discovery.

use std::process::Command;

/// Render `text` as a compact SVG QR code (4-module quiet zone, dark on white).
pub fn qr_svg(text: &str) -> Result<String, String> {
    let code = qrcode::QrCode::new(text.as_bytes()).map_err(|e| e.to_string())?;
    let w = code.width();
    let colors = code.to_colors();
    let quiet = 4usize;
    let size = w + quiet * 2;
    let mut path = String::new();
    for y in 0..w {
        for x in 0..w {
            if colors[y * w + x] == qrcode::types::Color::Dark {
                path.push_str(&format!("M{},{}h1v1h-1z", x + quiet, y + quiet));
            }
        }
    }
    Ok(format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {size} {size}\" shape-rendering=\"crispEdges\" role=\"img\" aria-label=\"QR code for {text}\"><rect width=\"{size}\" height=\"{size}\" fill=\"#ffffff\"/><path fill=\"#000000\" d=\"{path}\"/></svg>"
    ))
}

/// The Mac's primary LAN address (en0/en1), used when the server binds 0.0.0.0.
pub fn lan_ip() -> Option<String> {
    for iface in ["en0", "en1"] {
        if let Ok(out) = Command::new("/usr/sbin/ipconfig").args(["getifaddr", iface]).output() {
            if out.status.success() {
                let ip = String::from_utf8_lossy(&out.stdout).trim().to_string();
                if !ip.is_empty() && ip != "0.0.0.0" {
                    return Some(ip);
                }
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn qr_svg_has_expected_geometry() {
        let svg = qr_svg("http://a/").unwrap();
        assert!(svg.starts_with("<svg "));
        assert!(svg.contains("aria-label=\"QR code for http://a/\""));
        // Version 1 QR (21 modules) + 4-module quiet zone on each side = 29.
        assert!(svg.contains("viewBox=\"0 0 29 29\""), "unexpected geometry: {}", &svg[..120.min(svg.len())]);
        let modules = svg.matches('M').count();
        assert!(modules > 100, "expected a dense QR, got {modules} modules");
    }

    #[test]
    fn qr_svg_grows_for_longer_urls() {
        let short = qr_svg("http://localhost/").unwrap();
        let long = qr_svg("http://192.168.100.200:1313/some/quite/long/path/for/testing/").unwrap();
        let size = |s: &str| -> usize {
            s.split("viewBox=\"0 0 ").nth(1).unwrap().split(' ').next().unwrap().parse().unwrap()
        };
        assert!(size(&long) > size(&short), "longer URLs need a bigger QR");
    }
}
