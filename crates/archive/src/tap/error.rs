pub(crate) fn error_message(document: &str) -> Option<String> {
    let document = roxmltree::Document::parse(document).ok()?;

    let info = document.descendants().find(|node| {
        node.tag_name().name() == "INFO"
            && node.attribute("name") == Some("QUERY_STATUS")
            && node.attribute("value") == Some("ERROR")
    })?;

    let message = info.text().unwrap_or_default().trim();

    (!message.is_empty()).then(|| message.to_owned())
}
