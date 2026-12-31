// SPDX-License-Identifier: AGPL-3.0-only
//! The small part of XML that SOAP requests and DIDL-Lite metadata need.

pub(crate) fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            c => out.push(c),
        }
    }
    out
}

pub(crate) fn unescape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some((before, after)) = rest.split_once('&') {
        out.push_str(before);
        match after.split_once(';').and_then(|(entity, after)| Some((decode(entity)?, after))) {
            Some((c, after)) => {
                out.push(c);
                rest = after;
            }
            None => {
                out.push('&');
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

/// The character of an entity, without its `&` and `;`
fn decode(entity: &str) -> Option<char> {
    match entity {
        "amp" => Some('&'),
        "lt" => Some('<'),
        "gt" => Some('>'),
        "quot" => Some('"'),
        "apos" => Some('\''),
        _ => entity
            .strip_prefix("#x")
            .or_else(|| entity.strip_prefix("#X"))
            .and_then(|hex| u32::from_str_radix(hex, 16).ok())
            .or_else(|| entity.strip_prefix('#').and_then(|dec| dec.parse().ok()))
            .and_then(char::from_u32),
    }
}

/// The text of the first element with this local name, with or without a
/// namespace prefix. The text is unescaped, and a CDATA section is taken
/// as it is.
pub(crate) fn element_text(xml: &str, local_name: &str) -> Option<String> {
    let mut rest = xml;
    while let Some((_, tag_and_more)) = rest.split_once('<') {
        let (tag, after) = tag_and_more.split_once('>')?;
        rest = after;
        let full_name = tag.split(|c: char| c.is_whitespace() || c == '/').next().unwrap_or_default();
        // An end tag starts with "/", so its name is empty.
        let local = full_name.rsplit(':').next().unwrap_or(full_name);
        if local != local_name {
            continue;
        }
        if tag.ends_with('/') {
            return Some(String::new());
        }
        let (content, _) = after.split_once(&format!("</{full_name}>"))?;
        if let Some(cdata) = content.trim().strip_prefix("<![CDATA[").and_then(|c| c.strip_suffix("]]>")) {
            return Some(cdata.to_string());
        }
        return Some(unescape(content));
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escapes_and_unescapes() {
        let text = r#"<a href="x">Tom & Jerry's</a>"#;
        assert_eq!(unescape(&escape(text)), text);
        assert_eq!(unescape("&#65;&#x42;&unknown; &"), "AB&unknown; &");
        assert_eq!(unescape("a & b &amp; c"), "a & b & c");
        assert_eq!(unescape("&ü;€&"), "&ü;€&");
    }

    #[test]
    fn reads_soap_arguments() {
        let body = r#"<s:Envelope><s:Body><u:SetAVTransportURI xmlns:u="urn:x">
            <InstanceID>0</InstanceID><CurrentURI>http://h/a?b=1&amp;c=2</CurrentURI>
            <CurrentURIMetaData>&lt;DIDL-Lite&gt;&lt;dc:title&gt;Film&lt;/dc:title&gt;&lt;/DIDL-Lite&gt;</CurrentURIMetaData>
            <Empty/></u:SetAVTransportURI></s:Body></s:Envelope>"#;
        assert_eq!(element_text(body, "CurrentURI").as_deref(), Some("http://h/a?b=1&c=2"));
        let metadata = element_text(body, "CurrentURIMetaData").unwrap();
        assert_eq!(element_text(&metadata, "title").as_deref(), Some("Film"));
        assert_eq!(element_text(body, "Empty").as_deref(), Some(""));
        assert_eq!(element_text(body, "Missing"), None);
        assert_eq!(element_text("<a><![CDATA[x<y]]></a>", "a").as_deref(), Some("x<y"));
        assert_eq!(element_text("<d:a x=\"1\">ü</d:a>", "a").as_deref(), Some("ü"));
        assert_eq!(element_text("</a><a>b</a>", "a").as_deref(), Some("b"));
        assert_eq!(element_text("<a>never closed", "a"), None);
        assert_eq!(element_text("<a", "a"), None);
    }
}
