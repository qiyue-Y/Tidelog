use serde_json::Value;

const RULES: &str = "1. 只做压缩、串联、定位、计数。\n\
2. 不评价、不建议、不鼓励、不预测。\n\
3. 不生成原文中不存在的事实。\n\
4. 摘要每条不超过一句话，总条数不超过 5。\n\
5. 输出仅为 JSON，不带解释文字。\n\
6. 以下词不得出现在输出中：效率、完成率、坚持、执行力、进步、退步、优秀、不足、应该、建议、加油、继续保持、低于上周、超过平均。";

pub fn extract_system() -> String {
    format!(
        "{RULES}\n\
7. 只输出正文中真实存在的连续子串，不改写、不合并、不概括、不补全。\n\
8. 输出 JSON：{{\"candidates\":[{{\"text\":\"...\"}}]}}，没有可摘内容时 candidates 为空数组。"
    )
}

pub fn summarize_system() -> String {
    format!(
        "{RULES}\n\
7. did 最多 5 条、每条一句话，且必须能指回素材中的某条记录或某条线；只休息日时如实写一条「本周没有记录。」。\n\
8. threadNotes 的 id 必须是素材中给出的线 id。\n\
9. 输出 JSON：{{\"did\":[\"...\"],\"threadNotes\":[{{\"id\":\"...\",\"note\":\"...\"}}]}}。"
    )
}

pub fn parse_candidates(value: &Value) -> Vec<String> {
    value["candidates"]
        .as_array()
        .map(|items| {
            items
                .iter()
                .filter_map(|item| item["text"].as_str())
                .filter(|text| !text.trim().is_empty())
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default()
}

pub fn parse_summary(value: &Value) -> (Vec<String>, Vec<(String, String)>) {
    let did = value["did"]
        .as_array()
        .map(|items| {
            items
                .iter()
                .filter_map(|item| item.as_str())
                .filter(|text| !text.trim().is_empty())
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default();
    let notes = value["threadNotes"]
        .as_array()
        .map(|items| {
            items
                .iter()
                .filter_map(|item| {
                    let id = item["id"].as_str()?;
                    let note = item["note"].as_str()?;
                    if id.is_empty() || note.trim().is_empty() {
                        return None;
                    }
                    Some((id.to_string(), note.to_string()))
                })
                .collect()
        })
        .unwrap_or_default();
    (did, notes)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::{parse_candidates, parse_summary};

    #[test]
    fn parse_candidates_keeps_non_empty_text() {
        let value =
            json!({"candidates":[{"text":"改完综述"},{"text":"  "},{"text":"跑通脚本"},{}]});
        assert_eq!(parse_candidates(&value), vec!["改完综述", "跑通脚本"]);
        assert!(parse_candidates(&json!({})).is_empty());
    }

    #[test]
    fn parse_summary_keeps_valid_did_and_notes() {
        let value = json!({
            "did": ["改完综述", "  ", "跑通脚本"],
            "threadNotes": [{"id":"th_1","note":"推进 3 次"},{"id":"","note":"x"},{"id":"th_2","note":" "}]
        });
        let (did, notes) = parse_summary(&value);
        assert_eq!(did, vec!["改完综述", "跑通脚本"]);
        assert_eq!(notes, vec![("th_1".to_string(), "推进 3 次".to_string())]);
    }
}
