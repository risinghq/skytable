use roxmltree::Document;

pub fn truncated(xml: &[u8]) -> bool {
    let Ok(text) = std::str::from_utf8(xml) else {
        return false;
    };
    let Ok(document) = Document::parse(text.trim_end_matches(['\0', ' '])) else {
        return false;
    };

    document.descendants().any(|node| {
        matches!(node.tag_name().name(), "INFO" | "PARAM")
            && node.attribute("name") == Some("QUERY_STATUS")
            && node
                .attribute("value")
                .is_some_and(|value| value.trim().eq_ignore_ascii_case("OVERFLOW"))
    })
}
