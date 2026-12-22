pub const BLACKLIST: [&str; 14] = [
    "效率",
    "完成率",
    "坚持",
    "执行力",
    "进步",
    "退步",
    "优秀",
    "不足",
    "应该",
    "建议",
    "加油",
    "继续保持",
    "低于上周",
    "超过平均",
];

pub fn hits(text: &str) -> bool {
    BLACKLIST.iter().any(|word| text.contains(word))
}

/// 逐条过滤：命中整条丢弃，返回保留项与丢弃数。不静默放行、不触发重试。
pub fn filter(items: Vec<String>) -> (Vec<String>, usize) {
    let mut dropped = 0;
    let kept = items
        .into_iter()
        .filter(|item| {
            if hits(item) {
                dropped += 1;
                false
            } else {
                true
            }
        })
        .collect();
    (kept, dropped)
}

#[cfg(test)]
mod tests {
    use super::{BLACKLIST, filter, hits};

    #[test]
    fn every_blacklist_word_hits() {
        for word in BLACKLIST {
            assert!(hits(&format!("本周{word}有所变化")), "{word} 应命中");
        }
    }

    #[test]
    fn neutral_sentences_do_not_hit() {
        assert!(!hits("推进了毕设第三章，文献综述改完。"));
        assert!(!hits("本周没有记录。"));
        assert!(!hits("整理实验数据"));
    }

    #[test]
    fn filter_drops_only_offending_items() {
        let (kept, dropped) = filter(vec![
            "改完文献综述".to_string(),
            "建议提高执行力".to_string(),
            "跑通实验脚本".to_string(),
            "继续保持".to_string(),
        ]);
        assert_eq!(kept, vec!["改完文献综述", "跑通实验脚本"]);
        assert_eq!(dropped, 2);
    }
}
