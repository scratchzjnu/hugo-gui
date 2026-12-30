#[test]
fn tray_icon_bytes_decode() {
    let img = tauri::image::Image::from_bytes(include_bytes!("../icons/tray-idle.png")).unwrap();
    println!("tray idle: {}x{} len {}", img.width(), img.height(), img.rgba().len());
    assert_eq!((img.width(), img.height()), (22, 22));
    assert_eq!(img.rgba().len(), 22 * 22 * 4);
    match tauri::image::Image::from_bytes(include_bytes!("../icons/icon.png")) {
        Ok(i) => println!("icon.png: {}x{} len {}", i.width(), i.height(), i.rgba().len()),
        Err(e) => println!("icon.png decode error: {e}"),
    }
}
