use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize)]
#[serde(tag = "judge_name")]
pub enum SubmissionInfo {
    AtCoder {
        contest_id: String,
        problem_id: String,
        language_id: Option<String>,
    },
    Yukicoder {
        problem_no: u32,
        language_id: Option<String>,
    },
    Codeforces,
}

pub struct TestCase {
    pub input: String,
    pub output: String,
}
