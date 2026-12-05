use url::Url;

const UWS: &str = "http://www.ivoa.net/xml/UWS/v1.0";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Job {
    url: Url,
    limit: u64,
}

impl Job {
    pub(crate) fn new(url: Url, limit: u64) -> Job {
        Job { url, limit }
    }

    pub fn url(&self) -> &str {
        self.url.as_str()
    }

    pub fn limit(&self) -> u64 {
        self.limit
    }

    pub(crate) fn resource(&self, segments: &[&str]) -> Url {
        let mut url = self.url.clone();

        url.path_segments_mut()
            .expect("an http job URL has path segments")
            .pop_if_empty()
            .extend(segments);

        url
    }
}

pub(crate) fn error_summary(document: &str) -> Option<String> {
    let document = roxmltree::Document::parse(document).ok()?;

    let message = document
        .descendants()
        .find(|node| node.has_tag_name((UWS, "errorSummary")))?
        .children()
        .find(|node| node.has_tag_name((UWS, "message")))?
        .text()?
        .trim();

    (!message.is_empty()).then(|| message.to_owned())
}
