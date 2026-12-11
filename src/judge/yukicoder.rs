use crate::add;
use crate::contest::{SubmissionInfo, TestCase};
use crate::{config, util};
use anyhow::{Context, Result, anyhow, bail, ensure};
use reqwest::blocking::Client;
use reqwest::blocking::multipart::Form;
use reqwest::header::{HeaderMap, HeaderValue};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::str::FromStr;
use url::Url;

// AtCoderのセッション情報の型
#[derive(Serialize, Deserialize)]
struct YukicoderSession {
    api_key: String,
}

pub struct Yukicoder {
    base_url: Url,
    client: reqwest::blocking::Client,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct ContestInfoResponse {
    problem_id_list: Vec<u32>,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct SubmissionResponse {
    submission_id: u64,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct ProblemInfoResponse {
    no: u32,
}

impl Yukicoder {
    pub fn new() -> Result<Self> {
        let session = Self::load_session()?;
        let mut headers = HeaderMap::new();
        let mut value = HeaderValue::from_str(&format!("Bearer {}", session.api_key))?;
        value.set_sensitive(true);
        headers.insert(reqwest::header::AUTHORIZATION, value);
        Ok(Self {
            base_url: Url::from_str("https://yukicoder.me").unwrap(),
            client: Client::builder()
                .default_headers(headers)
                .user_agent("atcommand/0.1 (https://github.com/yoniha428/atcommand)")
                .build()?,
        })
    }

    pub fn add(&self, target: &str, lang: Option<&str>) -> Result<()> {
        let url = Url::from_str(target)?;
        let segments: Vec<_> = url
            .path_segments()
            .context("Invalid URL.")?
            .filter(|segment| !segment.is_empty())
            .collect();
        match segments.as_slice() {
            ["contests", contest_no] => self.add_contest(contest_no, lang),
            ["problems", "no", problem_no] => {
                self.add_problem(problem_no.parse::<u32>().context("Invalid URL.")?, lang)
            }
            ["problems", problem_id] => {
                let problem_no = self.id_to_no(problem_id.parse::<u32>()?)?;
                self.add_problem(problem_no, lang)
            }
            _ => bail!("Not problem/contest URL."),
        }
    }

    fn add_contest(&self, contest_no: &str, lang: Option<&str>) -> Result<()> {
        // 各問題の番号を取得する
        let contest_info = self
            .fetch_api_json::<ContestInfoResponse>(&format!("/api/v1/contest/id/{contest_no}"))?;

        for &problem_id in contest_info.problem_id_list.iter() {
            self.add_problem(self.id_to_no(problem_id)?, lang)?;
        }
        Ok(())
    }

    fn add_problem(&self, problem_no: u32, lang: Option<&str>) -> Result<()> {
        let problem_path = PathBuf::from(&format!("./yukicoder/{problem_no}"));
        let input_filenames = self
            .fetch_api_json::<Vec<String>>(&format!("/api/v1/problems/no/{problem_no}/file/in"))?;
        let output_filenames = self
            .fetch_api_json::<Vec<String>>(&format!("/api/v1/problems/no/{problem_no}/file/out"))?;
        let inputs: Vec<String> = input_filenames
            .iter()
            .filter(|filename| filename.contains("sample"))
            .map(|filename| {
                self.fetch_api_text(&format!(
                    "/api/v1/problems/no/{problem_no}/file/in/{filename}"
                ))
            })
            .collect::<Result<_>>()?;
        let outputs: Vec<String> = output_filenames
            .iter()
            .filter(|filename| filename.contains("sample"))
            .map(|filename| {
                self.fetch_api_text(&format!(
                    "/api/v1/problems/no/{problem_no}/file/out/{filename}"
                ))
            })
            .collect::<Result<_>>()?;

        ensure!(
            inputs.len() == outputs.len(),
            "Length of sample(input and output) must same."
        );
        let samples = inputs
            .into_iter()
            .zip(outputs)
            .map(|(input, output)| TestCase { input, output })
            .collect();
        let template = config::template_from_name(lang)?;
        let submission_info = SubmissionInfo::Yukicoder {
            problem_no,
            language_id: template.yukicoder_language_id.clone(),
        };
        add::add_problem(problem_path, samples, template, submission_info)
    }

    pub fn submit(&self, path: &Path) -> Result<()> {
        // コードを取得する
        let code = fs::read_to_string(path)?;

        // problem.tomlを取得する
        let info_path = path
            .parent()
            .ok_or(anyhow!("Problem folder not found"))?
            .join("problem.toml");
        let info =
            fs::read_to_string(info_path).context("problem.toml not found. Check -p option.")?;
        let info: SubmissionInfo =
            toml::from_str(&info).context("Failed to convert contest information from toml.")?;
        let SubmissionInfo::Yukicoder {
            problem_no,
            language_id,
        } = info
        else {
            bail!("This problem is not configured for Yukicoder.");
        };
        let language_id = language_id.ok_or(anyhow!("Language ID for Yukicoder is not set."))?;

        // APIからsubmitする
        let form = Form::new().text("lang", language_id).text("source", code);
        let response = self
            .client
            .post(
                self.base_url
                    .join(&format!("/api/v1/problems/no/{}/submit", problem_no))?,
            )
            .multipart(form)
            .send()?;

        ensure!(
            response.status().is_success(),
            "Submission failed: {}",
            response.text()?
        );
        let id = response
            .json::<SubmissionResponse>()
            .context("Response of API might be changed. Please contact developper.")?
            .submission_id;
        open::that(
            self.base_url
                .join(&format!("/submissions/{}", id))?
                .as_str(),
        )?;
        Ok(())
    }

    fn load_session() -> Result<YukicoderSession> {
        let session_path = config::data_dir()?;
        util::ensure_dir(&session_path)?;
        let session_path = session_path.join("yukicoder.toml");
        util::write_if_empty(
            &session_path,
            &toml::to_string(&YukicoderSession {
                api_key: "".to_owned(),
            })
            .unwrap(),
        )?;
        let session = fs::read_to_string(&session_path)?;
        let session: YukicoderSession = toml::from_str(&session).context(
            "Failed to load Yukicoder API key. Please check yukicoder.toml in data directory of atcommand.",
        )?;

        if session.api_key.is_empty() {
            eprintln!(
                "Warning: Yukicoder API key is empty. Please check yukicoder.toml in data directory of atcommand."
            );
        }

        Ok(session)
    }

    fn id_to_no(&self, problem_id: u32) -> Result<u32> {
        let problem_info =
            self.fetch_api_json::<ProblemInfoResponse>(&format!("/api/v1/problems/{problem_id}"))?;
        Ok(problem_info.no)
    }

    fn fetch_api_json<T: DeserializeOwned>(&self, endpoint: &str) -> Result<T> {
        let res = self
            .client
            .get(self.base_url.join(endpoint)?)
            .send()?
            .error_for_status()?;
        Ok(res.json::<T>()?)
    }

    fn fetch_api_text(&self, endpoint: &str) -> Result<String> {
        let res = self
            .client
            .get(self.base_url.join(endpoint)?)
            .send()?
            .error_for_status()?;
        Ok(res.text()?)
    }
}
