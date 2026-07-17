use scraper::{Html, Selector};

/// Parses an HTML proxy-list table (free-proxy-list.net / sslproxies.org /
/// us-proxy.org all share the same "IP Address | Port | ..." table shape)
/// using real CSS selectors rather than regex over raw text. This is a real
/// improvement over the earlier Go version's regex-only approach: those
/// sites render the IP and port in *separate* `<td>` cells with no colon
/// between them in the raw text, which a generic regex extractor can never
/// join back together — a proper HTML parser can, by reading cell-by-cell.
pub fn extract(html: &str) -> Vec<String> {
    let document = Html::parse_document(html);
    let row_sel = Selector::parse("table tbody tr").expect("valid selector");
    let cell_sel = Selector::parse("td").expect("valid selector");

    let mut out = Vec::new();
    for row in document.select(&row_sel) {
        let cells: Vec<String> = row
            .select(&cell_sel)
            .map(|c| c.text().collect::<String>().trim().to_string())
            .collect();
        if cells.len() >= 2 {
            let ip = &cells[0];
            let port = &cells[1];
            if !ip.is_empty() && !port.is_empty() && port.chars().all(|c| c.is_ascii_digit()) {
                out.push(format!("{ip}:{port}"));
            }
        }
    }
    out
}
