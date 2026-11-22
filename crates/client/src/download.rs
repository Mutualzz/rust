use anyhow::{Result, bail};

pub async fn download_public(url: &str, max_bytes: usize) -> Result<Vec<u8>> {
    let response = reqwest::Client::new().get(url).send().await?;
    if !response.status().is_success() {
        bail!("request for {url} failed with {}", response.status());
    }
    let bytes = response.bytes().await?;
    if bytes.len() > max_bytes {
        bail!("{url} is larger than {max_bytes} bytes");
    }
    Ok(bytes.to_vec())
}
