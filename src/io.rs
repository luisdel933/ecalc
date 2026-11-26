//! Entrada/salida de archivos. Nativo: diálogos del sistema. Web: descarga.

#[cfg(not(target_arch = "wasm32"))]
pub fn pick_open() -> Option<(String, String)> {
    let p = rfd::FileDialog::new()
        .add_filter("Proyecto eCalc", &["ecalc", "json"])
        .pick_file()?;
    let text = std::fs::read_to_string(&p).ok()?;
    Some((p.display().to_string(), text))
}

#[cfg(not(target_arch = "wasm32"))]
pub fn save_dialog(
    default_name: &str,
    ext: &str,
    desc: &str,
    content: &str,
) -> Result<Option<String>, String> {
    match rfd::FileDialog::new()
        .set_file_name(default_name)
        .add_filter(desc, &[ext])
        .save_file()
    {
        Some(p) => {
            std::fs::write(&p, content).map_err(|e| e.to_string())?;
            Ok(Some(p.display().to_string()))
        }
        None => Ok(None),
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub fn write_path(path: &str, content: &str) -> Result<(), String> {
    std::fs::write(path, content).map_err(|e| e.to_string())
}

#[cfg(target_arch = "wasm32")]
pub fn save_dialog(
    default_name: &str,
    _ext: &str,
    _desc: &str,
    content: &str,
) -> Result<Option<String>, String> {
    download(default_name, content)?;
    Ok(Some(default_name.to_string()))
}

#[cfg(target_arch = "wasm32")]
pub fn write_path(path: &str, content: &str) -> Result<(), String> {
    let name = path.rsplit(['/', '\\']).next().unwrap_or(path);
    download(name, content)
}

#[cfg(target_arch = "wasm32")]
fn download(filename: &str, content: &str) -> Result<(), String> {
    use eframe::wasm_bindgen::{JsCast, JsValue};
    let win = web_sys::window().ok_or("sin window")?;
    let doc = win.document().ok_or("sin document")?;
    let arr = js_sys::Array::new();
    arr.push(&JsValue::from_str(content));
    let opts = web_sys::BlobPropertyBag::new();
    opts.set_type("text/plain;charset=utf-8");
    let blob = web_sys::Blob::new_with_str_sequence_and_options(&arr, &opts)
        .map_err(|_| "no se pudo crear el Blob")?;
    let url = web_sys::Url::create_object_url_with_blob(&blob).map_err(|_| "URL inválida")?;
    let a: web_sys::HtmlAnchorElement = doc
        .create_element("a")
        .map_err(|_| "no se pudo crear <a>")?
        .dyn_into()
        .map_err(|_| "cast")?;
    a.set_href(&url);
    a.set_download(filename);
    a.click();
    let _ = web_sys::Url::revoke_object_url(&url);
    Ok(())
}
