use anyhow::{Result, anyhow};
use serde::{Deserialize, Serialize};
pub mod atcoder;
pub mod yukicoder;
pub mod codeforces;

#[derive(Serialize, Deserialize)]
pub enum Judge {
    AtCoder,
    Codeforces,
    Yukicoder,
}

pub fn detect_judge(target: &str) -> Result<Judge> {
    if let Ok(url) = url::Url::parse(target) {
        match url.host_str() {
            // URLならドメインで分ける
            Some("atcoder.jp") => Ok(Judge::AtCoder),
            Some("codeforces.com") => Ok(Judge::Codeforces),
            Some("yukicoder.me") => Ok(Judge::Yukicoder),
            _ => Err(anyhow!("Unsupported judge: {target}")),
        }
    } else {
        // URLでない場合はAtCoderに決め打つ
        // コンテストが存在しない場合はatcoder.rs側でErrを返す
        Ok(Judge::AtCoder)
    }
}
