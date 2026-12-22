use std::collections::{BTreeSet, HashMap};
use std::sync::OnceLock;

use jieba_rs::Jieba;
use serde::Serialize;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RepeatedWord {
    pub word: String,
    pub count: usize,
    pub dates: Vec<String>,
}

const MIN_COUNT: usize = 3;
const MAX_WORDS: usize = 5;

const STOPWORDS: &[&str] = &[
    "今天",
    "昨天",
    "明天",
    "上午",
    "下午",
    "晚上",
    "早上",
    "中午",
    "凌晨",
    "现在",
    "目前",
    "时候",
    "东西",
    "事情",
    "地方",
    "方面",
    "情况",
    "部分",
    "自己",
    "大家",
    "别人",
    "什么",
    "怎么",
    "这样",
    "那样",
    "这个",
    "那个",
    "这些",
    "那些",
    "一些",
    "一点",
    "一下",
    "一起",
    "一样",
    "之后",
    "之前",
    "以后",
    "以前",
    "里面",
    "外面",
    "上面",
    "下面",
    "前面",
    "后面",
    "中间",
    "后来",
    "刚才",
    "当时",
    "每天",
    "其实",
    "然后",
    "如果",
    "虽然",
    "而且",
    "或者",
    "还有",
    "因为",
    "所以",
    "但是",
    "还是",
    "已经",
    "就是",
    "没有",
    "可以",
    "可能",
    "应该",
    "需要",
    "觉得",
    "感觉",
    "知道",
    "开始",
    "最后",
    "第一次",
    "第二天",
    "时间",
    "日子",
];

fn jieba() -> &'static Jieba {
    static JIEBA: OnceLock<Jieba> = OnceLock::new();
    JIEBA.get_or_init(Jieba::new)
}

/// 摘要可溯源校验用：>=2 字、去停用词的词元集合。
pub fn content_tokens(text: &str) -> std::collections::HashSet<String> {
    jieba()
        .tag(text, false)
        .into_iter()
        .map(|token| token.word)
        .filter(|word| word.chars().count() >= 2 && !STOPWORDS.contains(word))
        .map(str::to_string)
        .collect()
}

pub fn repeated_words(docs: &[(String, String)]) -> Vec<RepeatedWord> {
    let jieba = jieba();
    let mut counts: HashMap<String, usize> = HashMap::new();
    let mut dates: HashMap<String, BTreeSet<String>> = HashMap::new();

    for (date, text) in docs {
        if text.trim().is_empty() {
            continue;
        }
        for tag in jieba.tag(text, true) {
            // 实测 jieba-rs 把「拖延 / 熬夜 / 开会」标成 v、「实验」标成 vn，
            // 只留 n* 会漏掉 PRD 里的例子，因此保留名词类与动词类（n* / v*）。
            if !(tag.tag.starts_with('n') || tag.tag.starts_with('v')) {
                continue;
            }
            let word = tag.word;
            if word.chars().count() < 2 || STOPWORDS.contains(&word) {
                continue;
            }
            *counts.entry(word.to_string()).or_insert(0) += 1;
            dates
                .entry(word.to_string())
                .or_default()
                .insert(date.clone());
        }
    }

    let mut words: Vec<RepeatedWord> = counts
        .into_iter()
        .filter(|(_, count)| *count >= MIN_COUNT)
        .map(|(word, count)| {
            let mut dates: Vec<String> = dates
                .remove(&word)
                .map(|set| set.into_iter().collect())
                .unwrap_or_default();
            dates.sort();
            RepeatedWord { word, count, dates }
        })
        .collect();
    words.sort_by(|a, b| b.count.cmp(&a.count).then(a.word.cmp(&b.word)));
    words.truncate(MAX_WORDS);
    words
}

#[cfg(test)]
mod tests {
    use super::repeated_words;

    fn docs(rows: &[(&str, &str)]) -> Vec<(String, String)> {
        rows.iter()
            .map(|(date, text)| (date.to_string(), text.to_string()))
            .collect()
    }

    #[test]
    fn counts_repeated_nouns_with_deduped_sorted_dates() {
        let words = repeated_words(&docs(&[
            ("2026-12-08", "继续看文献，整理文献"),
            ("2026-12-07", "晚上看了文献"),
            ("2026-12-09", "今天没有内容"),
        ]));
        assert_eq!(words.len(), 1);
        assert_eq!(words[0].word, "文献");
        assert_eq!(words[0].count, 3);
        assert_eq!(words[0].dates, vec!["2026-12-07", "2026-12-08"]);
    }

    #[test]
    fn drops_stopwords_short_words_and_below_threshold() {
        let words = repeated_words(&docs(&[("2026-12-07", "时候 时候 时候 书 书 书 月亮")]));
        assert!(words.is_empty(), "unexpected words: {words:?}");
    }

    #[test]
    fn caps_at_five_sorted_by_count() {
        let words = repeated_words(&docs(&[
            (
                "2026-12-07",
                "文献文献文献 实验实验实验 数据数据数据 论文论文论文 周报周报周报 项目项目项目",
            ),
            ("2026-12-08", "项目项目项目"),
        ]));
        assert_eq!(words.len(), 5);
        assert_eq!(words[0].word, "项目");
        assert_eq!(words[0].count, 6);
    }

    #[test]
    fn keeps_verbs_and_vn_words_like_prd_examples() {
        let words = repeated_words(&docs(&[(
            "2026-12-07",
            "拖延 拖延 拖延 熬夜 熬夜 熬夜 实验 实验 实验",
        )]));
        let word_list: Vec<&str> = words.iter().map(|item| item.word.as_str()).collect();
        assert!(word_list.contains(&"拖延"), "got: {words:?}");
        assert!(word_list.contains(&"熬夜"), "got: {words:?}");
        assert!(word_list.contains(&"实验"), "got: {words:?}");
    }

    #[test]
    fn empty_docs_return_empty() {
        assert!(repeated_words(&[]).is_empty());
        assert!(repeated_words(&docs(&[("2026-12-07", "   ")])).is_empty());
    }
}
