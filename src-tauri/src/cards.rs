// Native Feishu card, no markdown, callback, external images or deep links.
use serde_json::{json, Value};

pub fn build(title: &str, color: &str, headline: &str, lines: &[String], footer: &str) -> Value {
    let block = |text: &str| json!({"tag":"div","text":{"tag":"plain_text","content":text}});
    let mut parts = vec![block(headline)];
    if !lines.is_empty() {
        parts.push(block(&lines.join("\n")))
    }
    parts.push(json!({"tag":"hr"}));
    parts.push(json!({"tag":"note","elements":[{"tag":"plain_text","content":footer}]}));
    json!({"config":{"wide_screen_mode":true,"enable_forward":false},
    "header":{"template":color,"title":{"tag":"plain_text","content":title}},
    "elements":parts})
}
pub fn message(text: &str) -> Value {
    let (origin, body) = text.split_once('\n').unwrap_or((text, "本机验证"));
    let (lead, extra) = body.split_once('\n').unwrap_or((body, ""));
    if origin.starts_with("Lark Bridge 本机验证") {
        return build("Lark Bridge · 本机验证", "blue", origin, &[], lead);
    }
    let group = lead.contains("群内 @我");
    let kind = if lead.starts_with("会后汇总") {
        "会后汇总"
    } else if origin.contains("联调") {
        "联调测试"
    } else if group {
        "群内提及"
    } else if lead.contains("条新群消息") {
        "群消息提醒"
    } else {
        "私聊提醒"
    };
    let title = format!(
        "{}  ·  {kind}",
        origin.strip_prefix("Lark Bridge · ").unwrap_or(origin)
    );
    let extra = if extra.is_empty() {
        vec![]
    } else {
        vec![extra.to_owned()]
    };
    let footer = if extra.is_empty() {
        "Lark Bridge  ·  仅计数"
    } else {
        "Lark Bridge  ·  本机摘录"
    };
    build(
        &title,
        if lead.starts_with("重点 ·") {
            "red"
        } else if group {
            "purple"
        } else {
            "turquoise"
        },
        lead,
        &extra,
        footer,
    )
}
pub fn notification(text: &str, idx: usize) -> Value {
    let mut card = message(text);
    let palette = [
        "turquoise",
        "blue",
        "purple",
        "orange",
        "indigo",
        "green",
        "wathet",
        "violet",
        "carmine",
        "lime",
    ];
    if card["header"]["template"] != "red" {
        card["header"]["template"] = json!(palette[idx % palette.len()]);
    }
    let now = chrono::Local::now().format("%m/%d %H:%M").to_string();
    if let Some(footer) = card["elements"].as_array_mut().and_then(|v| v.last_mut()) {
        let old = footer["elements"][0]["content"]
            .as_str()
            .unwrap_or_default();
        footer["elements"][0]["content"] = json!(format!("{old}  ·  {now} 发送"));
    }
    card
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn plain_text_only_and_no_echo() {
        let card =
            message("Lark Bridge · 账号 A\n1 条新群内 @我\n<at id=all> [x](https://example.com)");
        assert_eq!(card["header"]["template"], "purple");
        assert_eq!(card["elements"][1]["text"]["tag"], "plain_text");
        assert!(!card.to_string().contains("markdown"));
        let proof = message("Lark Bridge 本机验证 · 123456\n5 分钟内有效。");
        assert!(!proof["header"].to_string().contains("123456"));
        assert!(proof["elements"][0].to_string().contains("123456"));
    }
}
