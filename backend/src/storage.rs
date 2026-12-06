//! File storage for uploaded files and generated image thumbnails.

use std::path::{Path, PathBuf};

use tokio::io::AsyncReadExt;

#[derive(Clone, Debug)]
pub struct LocalFileStorage {
    root: PathBuf,
}

impl LocalFileStorage {
    pub fn new(root: PathBuf) -> Self {
        Self { root }
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    async fn resolve(&self, key: &str) -> anyhow::Result<PathBuf> {
        crate::routes::files::safe_upload_path_async(&self.root, key).await
    }

    async fn resolve_thumb(&self, key: &str) -> anyhow::Result<PathBuf> {
        let thumbs_dir = self.root.join(".thumbs");
        if let Ok(meta) = tokio::fs::symlink_metadata(&thumbs_dir).await {
            if meta.file_type().is_symlink() {
                anyhow::bail!("refusing symlink thumbnails directory");
            }
        }
        crate::routes::files::safe_upload_path_async(&thumbs_dir, key).await
    }

    pub async fn put(&self, key: &str, data: &[u8]) -> anyhow::Result<()> {
        let path = self.resolve(key).await?;
        tokio::fs::create_dir_all(&self.root).await?;
        tokio::fs::write(&path, data).await?;
        Ok(())
    }

    pub async fn read_bytes(&self, key: &str) -> anyhow::Result<Vec<u8>> {
        let path = self.resolve(key).await?;
        let mut file = tokio::fs::File::open(&path).await?;
        let mut buf = Vec::new();
        file.read_to_end(&mut buf).await?;
        Ok(buf)
    }

    pub async fn open(&self, key: &str) -> anyhow::Result<tokio::fs::File> {
        let path = self.resolve(key).await?;
        Ok(tokio::fs::File::open(&path).await?)
    }

    pub async fn delete(&self, key: &str) -> anyhow::Result<()> {
        let path = self.resolve(key).await?;
        if let Err(e) = tokio::fs::remove_file(&path).await {
            if e.kind() != std::io::ErrorKind::NotFound {
                return Err(e.into());
            }
        }
        if let Ok(thumb) = self.resolve_thumb(key).await {
            let _ = tokio::fs::remove_file(&thumb).await;
        }
        Ok(())
    }

    pub async fn put_thumb(&self, key: &str, data: &[u8]) -> anyhow::Result<()> {
        let path = self.resolve_thumb(key).await?;
        tokio::fs::create_dir_all(self.root.join(".thumbs")).await?;
        tokio::fs::write(&path, data).await?;
        Ok(())
    }

    pub async fn open_thumb(&self, key: &str) -> anyhow::Result<tokio::fs::File> {
        let path = self.resolve_thumb(key).await?;
        Ok(tokio::fs::File::open(&path).await?)
    }

    pub async fn exists_thumb(&self, key: &str) -> anyhow::Result<bool> {
        let path = self.resolve_thumb(key).await?;
        Ok(tokio::fs::try_exists(&path).await.unwrap_or(false))
    }
}
