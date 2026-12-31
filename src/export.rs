use crate::{
    model::{DialogNode, NodeKind},
    play::Story,
};

fn html(nodes: &[DialogNode]) -> Result<String, &'static str> {
    let story = Story::new(nodes);
    let start = story.start.ok_or("Add a Start node before exporting.")?;
    let scenes: Vec<_> = nodes.iter().map(|node| serde_json::json!({
        "title":node.title,"speaker":node.speaker,"text":node.text,"end":node.kind==NodeKind::End
    })).collect();
    let data = serde_json::json!({"edition":uuid::Uuid::new_v4().to_string(),"cast":nodes[0].cast,"start":start,"initial":story.initial,"routes":story.routes,"scenes":scenes});
    // Prevent story text from closing the JSON script element.
    Ok(include_str!("story.html").replacen(
        "__DATA__",
        &data.to_string().replace('<', r"\u003c"),
        1,
    ))
}

pub fn download(nodes: &[DialogNode]) -> Result<(), &'static str> {
    save(&html(nodes)?, "story.html", "text/html")
        .map_err(|_| "Download unavailable. Allow downloads and try again.")
}

pub fn save(page: &str, filename: &str, mime: &str) -> Result<(), wasm_bindgen::JsValue> {
    use wasm_bindgen::{JsCast, closure::Closure};
    let window = web_sys::window().ok_or("window")?;
    let document = window.document().ok_or("document")?;
    let link = document
        .create_element("a")?
        .dyn_into::<web_sys::HtmlAnchorElement>()?;
    let parts = js_sys::Array::of1(&page.into());
    let options = web_sys::BlobPropertyBag::new();
    options.set_type(&format!("{mime};charset=utf-8"));
    let blob = web_sys::Blob::new_with_str_sequence_and_options(&parts, &options)?;
    let url = web_sys::Url::create_object_url_with_blob(&blob)?;
    link.set_href(&url);
    link.set_download(filename);
    link.click();
    let release = Closure::once_into_js(move || {
        let _ = web_sys::Url::revoke_object_url(&url);
    });
    window.set_timeout_with_callback_and_timeout_and_arguments_0(release.unchecked_ref(), 1000)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn needs_start_and_keeps_markup_inert() {
        assert!(html(&[]).is_err());
        let mut graph = crate::model::sample_dialog();
        graph[1].text = "</script><script>alert(1)</script>🗝".into();
        let page = html(&graph).unwrap();
        assert_eq!(page.matches("</script>").count(), 2);
        assert!(!page.contains("src="));
        assert!(!page.contains("https://"));
        assert!(page.contains(r"\u003c/script>"));
    }
}
