use std::sync::Arc;

use anyhow::Result;
use bytes::Bytes;
use object_store::{ObjectStore, ObjectStoreExt, aws::AmazonS3Builder, path::Path as ObjectPath};
use serde::{Serialize, de::DeserializeOwned};
use uuid::Uuid;

use crate::config::S3Config;

#[derive(Clone)]
pub struct CaptureStorage {
    bucket: String,
    store: Arc<dyn ObjectStore>,
}

impl CaptureStorage {
    pub fn new(config: &S3Config) -> Result<Self> {
        let store = AmazonS3Builder::new()
            .with_access_key_id(config.access_key_id.clone())
            .with_secret_access_key(config.secret_access_key.clone())
            .with_region(config.region.clone())
            .with_bucket_name(config.bucket.clone())
            .with_endpoint(config.endpoint.clone())
            .with_allow_http(config.allow_http)
            .with_virtual_hosted_style_request(false)
            .build()?;

        Ok(Self {
            bucket: config.bucket.clone(),
            store: Arc::new(store),
        })
    }

    pub fn bucket(&self) -> &str {
        &self.bucket
    }

    pub async fn put_capture(
        &self,
        owner_subject: &str,
        capture_id: Uuid,
        file_name: &str,
        bytes: &[u8],
    ) -> Result<String> {
        let key = format!(
            "captures/{}/{}/{}",
            sanitize_segment(owner_subject),
            capture_id,
            sanitize_segment(file_name)
        );
        let path = ObjectPath::from(key.clone());
        self.store
            .put(&path, Bytes::copy_from_slice(bytes).into())
            .await?;
        Ok(key)
    }

    pub async fn get_capture(&self, key: &str) -> Result<Bytes> {
        let path = ObjectPath::from(key.to_string());
        let bytes = self.store.get(&path).await?.bytes().await?;
        Ok(bytes)
    }

    pub async fn delete_capture(&self, key: &str) -> Result<()> {
        self.delete_object(key).await
    }

    pub async fn put_protocol_database(
        &self,
        owner_subject: &str,
        database_id: Uuid,
        file_name: &str,
        bytes: &[u8],
    ) -> Result<String> {
        let key = format!(
            "protocol-databases/{}/{}/{}",
            sanitize_segment(owner_subject),
            database_id,
            sanitize_segment(file_name)
        );
        let path = ObjectPath::from(key.clone());
        self.store
            .put(&path, Bytes::copy_from_slice(bytes).into())
            .await?;
        Ok(key)
    }

    pub async fn get_protocol_database(&self, key: &str) -> Result<Bytes> {
        let path = ObjectPath::from(key.to_string());
        let bytes = self.store.get(&path).await?.bytes().await?;
        Ok(bytes)
    }

    pub async fn put_object(&self, key: &str, bytes: &[u8]) -> Result<()> {
        let path = ObjectPath::from(key.to_string());
        self.store
            .put(&path, Bytes::copy_from_slice(bytes).into())
            .await?;
        Ok(())
    }

    pub async fn put_global_protocol(
        &self,
        protocol_id: Uuid,
        file_name: &str,
        bytes: &[u8],
    ) -> Result<String> {
        let key = format!(
            "global-protocols/{}/{}",
            protocol_id,
            sanitize_segment(file_name)
        );
        let path = ObjectPath::from(key.clone());
        self.store
            .put(&path, Bytes::copy_from_slice(bytes).into())
            .await?;
        Ok(key)
    }

    pub async fn put_decoded_sector<T: Serialize>(
        &self,
        capture_id: Uuid,
        sector_index: usize,
        value: &T,
    ) -> Result<String> {
        let key = format!("decoded/{capture_id}/sectors/{sector_index}.json");
        self.put_json(&key, value).await?;
        Ok(key)
    }

    pub async fn get_json<T: DeserializeOwned>(&self, key: &str) -> Result<T> {
        let path = ObjectPath::from(key.to_string());
        let bytes = self.store.get(&path).await?.bytes().await?;
        Ok(serde_json::from_slice(bytes.as_ref())?)
    }

    pub async fn delete_object(&self, key: &str) -> Result<()> {
        let path = ObjectPath::from(key.to_string());
        self.store.delete(&path).await?;
        Ok(())
    }

    async fn put_json<T: Serialize>(&self, key: &str, value: &T) -> Result<()> {
        let path = ObjectPath::from(key.to_string());
        let bytes = serde_json::to_vec(value)?;
        self.store.put(&path, Bytes::from(bytes).into()).await?;
        Ok(())
    }
}

fn sanitize_segment(value: &str) -> String {
    let sanitized = value
        .chars()
        .map(|char| match char {
            'a'..='z' | 'A'..='Z' | '0'..='9' | '.' | '_' | '-' => char,
            _ => '_',
        })
        .collect::<String>();

    if sanitized.is_empty() {
        "capture".to_string()
    } else {
        sanitized
    }
}
