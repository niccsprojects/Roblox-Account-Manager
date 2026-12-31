pub struct AccountStore {
    accounts: Mutex<Vec<Account>>,
    password_hash: Mutex<Option<Vec<u8>>>,
    master_key: Mutex<Option<Vec<u8>>>,
    user_locked: Mutex<bool>,
    loaded: Mutex<bool>,
    saving: Mutex<()>,
    file_path: PathBuf,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OldAccountImportSummary {
    pub total: usize,
    pub added: usize,
    pub replaced: usize,
    pub skipped: usize,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VaultBackup {
    pub accounts: usize,
    pub saved_at: DateTime<Utc>,
}

const IMPORT_PASSWORD_REQUIRED: &str = "IMPORT_PASSWORD_REQUIRED";

impl AccountStore {
    pub fn new(file_path: PathBuf) -> Self {
        Self {
            accounts: Mutex::new(Vec::new()),
            password_hash: Mutex::new(None),
            master_key: Mutex::new(None),
            user_locked: Mutex::new(false),
            loaded: Mutex::new(false),
            saving: Mutex::new(()),
            file_path,
        }
    }

    fn key_file_path(&self) -> PathBuf {
        vault_key::key_file_path_for(&self.file_path)
    }

    fn set_session_key(&self, hash: Vec<u8>, master: Option<Vec<u8>>) -> Result<(), String> {
        let mut password_hash = self.password_hash.lock().map_err(|e| e.to_string())?;
        *password_hash = Some(hash);
        drop(password_hash);
        let mut master_key = self.master_key.lock().map_err(|e| e.to_string())?;
        *master_key = master;
        Ok(())
    }

    #[cfg(target_os = "windows")]
    fn opens_without_password(&self) -> bool {
        self.key_file_path().exists()
    }

    #[cfg(not(target_os = "windows"))]
    fn opens_without_password(&self) -> bool {
        !self.lock_marker_path().exists()
    }

    #[cfg(not(target_os = "windows"))]
    fn lock_marker_path(&self) -> PathBuf {
        self.file_path.with_extension("locked")
    }

    fn mark_locked(&self, _locked: bool) -> Result<(), String> {
        #[cfg(not(target_os = "windows"))]
        {
            let marker = self.lock_marker_path();
            if _locked {
                fs::write(&marker, b"").map_err(|e| format!("Failed to mark the lock: {}", e))?;
            } else if marker.exists() {
                fs::remove_file(&marker).map_err(|e| format!("Failed to clear the lock: {}", e))?;
            }
        }
        Ok(())
    }

    pub fn is_encrypted(&self) -> Result<bool, String> {
        if !self.file_path.exists() {
            return Ok(false);
        }

        let data = fs::read(&self.file_path)
            .map_err(|e| format!("Failed to read account file: {}", e))?;

        Ok(crypto::is_encrypted(&data))
    }

    pub fn needs_password(&self, recovery_hashes: &[Vec<u8>]) -> Result<bool, String> {
        {
            let password_hash = self.password_hash.lock().map_err(|e| e.to_string())?;
            if password_hash.is_some() {
                return Ok(false);
            }
        }

        if !self.file_path.exists() {
            return Ok(false);
        }

        let data = fs::read(&self.file_path)
            .map_err(|e| format!("Failed to read account file: {}", e))?;

        if !crypto::is_encrypted(&data) {
            return Ok(self.has_backup() && !Self::is_readable_plain(&data));
        }

        let key_path = self.key_file_path();
        let master = vault_key::load_master_key(&key_path, recovery_hashes);
        let master_hash = master.as_ref().map(|m| vault_key::master_password_hash(m));
        let device_candidates = crypto::fresh_device_hash_candidates();

        let mut decrypted: Option<Vec<u8>> = None;
        let mut used_master = false;
        let mut used_primary_device = false;

        if let Some(hash) = master_hash.as_ref() {
            if let Ok(content) = crypto::decrypt(&data, hash) {
                decrypted = Some(content);
                used_master = true;
            }
        }
        if decrypted.is_none() {
            for (index, hash) in device_candidates
                .iter()
                .chain(recovery_hashes.iter())
                .enumerate()
            {
                if let Ok(content) = crypto::decrypt(&data, hash) {
                    decrypted = Some(content);
                    used_primary_device = index == 0;
                    break;
                }
            }
        }

        let Some(decrypted) = decrypted else {
            return Ok(true);
        };

        let accounts = Self::parse_accounts_json(&decrypted)?;
        let mut store = self.accounts.lock().map_err(|e| e.to_string())?;
        *store = accounts;
        drop(store);
        let mut user_locked = self.user_locked.lock().map_err(|e| e.to_string())?;
        *user_locked = false;
        drop(user_locked);
        let mut loaded = self.loaded.lock().map_err(|e| e.to_string())?;
        *loaded = true;
        drop(loaded);

        if used_master {
            vault_key::ensure_key_backup(&key_path);
            self.set_session_key(
                master_hash.expect("master hash present when used_master"),
                master,
            )?;
            return Ok(false);
        }

        let primary_device_hash = device_candidates
            .first()
            .cloned()
            .unwrap_or_else(crypto::device_password_hash);

        #[cfg(target_os = "windows")]
        let should_save = {
            let master_bytes = master.unwrap_or_else(vault_key::generate_master_key);
            match vault_key::store_master_key(&key_path, &master_bytes, &primary_device_hash) {
                Ok(()) => {
                    let new_hash = vault_key::master_password_hash(&master_bytes);
                    self.set_session_key(new_hash, Some(master_bytes))?;
                    true
                }
                Err(e) => {
                    eprintln!("Warning: Failed to write vault key file: {}", e);
                    self.set_session_key(primary_device_hash, None)?;
                    !used_primary_device
                }
            }
        };
        #[cfg(not(target_os = "windows"))]
        let should_save = {
            self.set_session_key(primary_device_hash, None)?;
            !used_primary_device
        };

        if should_save {
            if let Err(e) = self.save() {
                eprintln!(
                    "Warning: Failed to re-encrypt account file with current key: {}",
                    e
                );
            }
        }

        Ok(false)
    }

    fn has_backup(&self) -> bool {
        fs::metadata(atomic_file::backup_path(&self.file_path)).is_ok_and(|m| m.len() > 0)
    }

    fn is_readable_plain(data: &[u8]) -> bool {
        !data.is_empty() && Self::decode_plain_or_legacy_accounts(data).is_ok()
    }

    fn open_backup(
        &self,
        password: Option<&str>,
        recovery_hashes: &[Vec<u8>],
    ) -> Option<(Vec<u8>, Vec<u8>, VaultBackup)> {
        let path = atomic_file::backup_path(&self.file_path);
        let data = fs::read(&path).ok().filter(|data| crypto::is_encrypted(data))?;
        let hashes = match password {
            Some(password) => vec![crypto::hash_password(password.trim())],
            None => {
                if !self.opens_without_password() {
                    return None;
                }
                vault_key::load_master_key(&self.key_file_path(), recovery_hashes)
                    .map(|master| vault_key::master_password_hash(&master))
                    .into_iter()
                    .chain(crypto::fresh_device_hash_candidates())
                    .chain(recovery_hashes.iter().cloned())
                    .collect()
            }
        };
        let (content, hash) = hashes
            .into_iter()
            .find_map(|hash| Some((crypto::decrypt(&data, &hash).ok()?, hash)))?;
        let accounts = Self::parse_accounts_json(&content).ok()?.len();
        let saved_at: DateTime<Utc> = fs::metadata(&path).and_then(|m| m.modified()).ok()?.into();
        Some((data, hash, VaultBackup { accounts, saved_at }))
    }

    pub fn backup_offer(
        &self,
        password: Option<&str>,
        recovery_hashes: &[Vec<u8>],
    ) -> Result<Option<VaultBackup>, String> {
        if *self.loaded.lock().map_err(|e| e.to_string())? || !self.file_path.exists() {
            return Ok(None);
        }
        Ok(self
            .open_backup(password, recovery_hashes)
            .map(|(_, _, offer)| offer))
    }

    pub fn restore_backup(
        &self,
        password: Option<&str>,
        recovery_hashes: &[Vec<u8>],
    ) -> Result<(), String> {
        if *self.loaded.lock().map_err(|e| e.to_string())? {
            return Err("The account file is already open".into());
        }
        let (data, hash, _) = self
            .open_backup(password, recovery_hashes)
            .ok_or("The backup could not be opened")?;
        let mut current = fs::read(&self.file_path)
            .map_err(|e| format!("Failed to read the current account file: {}", e))?;
        if !current.is_empty() && !crypto::is_encrypted(&current) {
            current = crypto::encrypt(&current, &hash)
                .map_err(|e| format!("Failed to protect the current account file: {}", e))?;
        }
        atomic_file::write_without_backup(&self.replaced_path(), &current)
            .map_err(|e| format!("Failed to keep the current account file: {}", e))?;
        atomic_file::write_without_backup(&self.file_path, &data)?;
        match password {
            Some(password) => self.load_with_password(password),
            None if self.needs_password(recovery_hashes)? => {
                Err("The backup could not be opened".into())
            }
            None => Ok(()),
        }
    }

    pub fn rekey_after_identifier_change(&self, new_identifier: &str) -> Result<(), String> {
        {
            let user_locked = self.user_locked.lock().map_err(|e| e.to_string())?;
            if *user_locked {
                return Ok(());
            }
        }

        let new_device_hash = crypto::device_hash_for_identifier(new_identifier);
        let key_path = self.key_file_path();

        let master = self.master_key.lock().map_err(|e| e.to_string())?.clone();
        if let Some(master) = master {
            return vault_key::store_master_key(&key_path, &master, &new_device_hash);
        }

        let loaded = *self.loaded.lock().map_err(|e| e.to_string())?;
        if !loaded {
            let existing_len = fs::metadata(&self.file_path).map(|m| m.len()).unwrap_or(0);
            if existing_len > 0 {
                return Err("Account vault is locked; cannot rekey it".to_string());
            }
            return self.set_session_key(new_device_hash, None);
        }

        self.set_session_key(new_device_hash, None)?;
        self.save()
    }

    pub fn load(&self) -> Result<(), String> {
        {
            let loaded = self.loaded.lock().map_err(|e| e.to_string())?;
            if *loaded {
                return Ok(());
            }
        }

        if !self.file_path.exists() {
            let mut loaded = self.loaded.lock().map_err(|e| e.to_string())?;
            *loaded = true;
            return Ok(());
        }

        let data = fs::read(&self.file_path)
            .map_err(|e| format!("Failed to read account file: {}", e))?;

        if data.is_empty() {
            if self.has_backup() {
                return Err("The account file is empty".to_string());
            }
            let mut loaded = self.loaded.lock().map_err(|e| e.to_string())?;
            *loaded = true;
            return Ok(());
        }

        let was_encrypted = crypto::is_encrypted(&data);
        let accounts = self.decode_accounts_for_load(&data)?;
        let should_migrate = !was_encrypted && !accounts.is_empty();

        let mut store = self.accounts.lock().map_err(|e| e.to_string())?;
        *store = accounts;
        drop(store);

        let mut loaded = self.loaded.lock().map_err(|e| e.to_string())?;
        *loaded = true;
        drop(loaded);

        if should_migrate {
            if let Err(e) = self.save() {
                eprintln!(
                    "Warning: Failed to migrate account file to encrypted storage: {}",
                    e
                );
            }
        }

        Ok(())
    }

    pub fn load_with_password(&self, password: &str) -> Result<(), String> {
        let hash = crypto::hash_password(password.trim());
        if !self.file_path.exists() {
            let mut password_hash = self.password_hash.lock().map_err(|e| e.to_string())?;
            *password_hash = Some(hash);
            drop(password_hash);
            let mut user_locked = self.user_locked.lock().map_err(|e| e.to_string())?;
            *user_locked = true;
            return Ok(());
        }

        let data = fs::read(&self.file_path)
            .map_err(|e| format!("Failed to read account file: {}", e))?;

        if data.is_empty() && self.has_backup() {
            return Err("The account file is empty".to_string());
        }

        if data.is_empty() {
            let mut accounts = self.accounts.lock().map_err(|e| e.to_string())?;
            *accounts = Vec::new();
            drop(accounts);
            let mut password_hash = self.password_hash.lock().map_err(|e| e.to_string())?;
            *password_hash = Some(hash);
            drop(password_hash);
            let mut user_locked = self.user_locked.lock().map_err(|e| e.to_string())?;
            *user_locked = true;
            return Ok(());
        }

        let accounts = if crypto::is_encrypted(&data) {
            let decrypted =
                crypto::decrypt(&data, &hash).map_err(|e| format!("Failed to decrypt: {}", e))?;
            Self::parse_accounts_json(&decrypted)?
        } else {
            Self::decode_plain_or_legacy_accounts(&data)?
        };

        let mut store = self.accounts.lock().map_err(|e| e.to_string())?;
        *store = accounts;
        drop(store);

        let mut password_hash = self.password_hash.lock().map_err(|e| e.to_string())?;
        *password_hash = Some(hash);
        drop(password_hash);
        let mut user_locked = self.user_locked.lock().map_err(|e| e.to_string())?;
        *user_locked = true;
        drop(user_locked);
        let mut loaded = self.loaded.lock().map_err(|e| e.to_string())?;
        *loaded = true;
        drop(loaded);
        self.set_aside_foreign_backup(password);
        self.mark_locked(true)?;
        Ok(())
    }

    fn set_aside_foreign_backup(&self, password: &str) {
        let path = atomic_file::backup_path(&self.file_path);
        let backup = fs::read(&path).unwrap_or_default();
        if backup.is_empty()
            || crypto::decrypt(&backup, &crypto::hash_password(password.trim())).is_ok()
        {
            return;
        }
        let opens_on_this_device = crypto::fresh_device_hash_candidates()
            .iter()
            .any(|hash| crypto::decrypt(&backup, hash).is_ok());
        let done = if opens_on_this_device {
            atomic_file::remove_backup(&self.file_path)
        } else {
            atomic_file::replace(&path, &self.replaced_path())
        };
        if let Err(e) = done {
            eprintln!("{}", e);
        }
    }

    fn replaced_path(&self) -> PathBuf {
        let stamp = Utc::now().format("%Y%m%d-%H%M%S%3f");
        self.file_path.with_extension(format!("replaced-{stamp}.json"))
    }

    fn ensure_unlocked(&self) -> Result<(), String> {
        if *self.loaded.lock().map_err(|e| e.to_string())? {
            return Ok(());
        }
        let has_data = fs::metadata(&self.file_path)
            .is_ok_and(|m| m.len() > 0 || self.has_backup());
        if has_data {
            return Err(
                "Refusing to overwrite existing account data before it was unlocked".to_string(),
            );
        }
        Ok(())
    }

    pub fn save(&self) -> Result<(), String> {
        let _saving = self.saving.lock().map_err(|e| e.to_string())?;
        let replaces_encrypted_file =
            fs::read(&self.file_path).is_ok_and(|data| crypto::is_encrypted(&data));
        self.save_with(if replaces_encrypted_file {
            atomic_file::write
        } else {
            atomic_file::write_without_backup
        })
    }

    fn save_with(&self, write: fn(&Path, &[u8]) -> Result<(), String>) -> Result<(), String> {
        self.ensure_unlocked()?;
        #[cfg(target_os = "windows")]
        self.ensure_default_key()?;

        let accounts = self.accounts.lock().map_err(|e| e.to_string())?;

        let json = serde_json::to_string_pretty(&*accounts)
            .map_err(|e| format!("Failed to serialize accounts: {}", e))?;

        let password_hash = self.password_hash.lock().map_err(|e| e.to_string())?;
        let hash = password_hash
            .as_ref()
            .cloned()
            .unwrap_or_else(crypto::device_password_hash);
        drop(password_hash);

        let data = crypto::encrypt(&json, &hash).map_err(|e| format!("Failed to encrypt: {}", e))?;

        write(&self.file_path, &data)
            .map_err(|e| format!("Failed to write account file: {}", e))?;

        let mut loaded = self.loaded.lock().map_err(|e| e.to_string())?;
        *loaded = true;

        Ok(())
    }

    pub fn set_password(&self, password: Option<&str>) -> Result<(), String> {
        if let Some(value) = password {
            let trimmed = value.trim();
            if trimmed.is_empty() {
                return Err("Password cannot be empty".to_string());
            }
            if trimmed.chars().count() < 8 {
                return Err("Password must be at least 8 characters".to_string());
            }
        }
        let _saving = self.saving.lock().map_err(|e| e.to_string())?;
        self.ensure_unlocked()?;

        let previous_hash = self.password_hash.lock().map_err(|e| e.to_string())?.clone();
        let previous_master = self.master_key.lock().map_err(|e| e.to_string())?.clone();
        let previous_locked = *self.user_locked.lock().map_err(|e| e.to_string())?;

        let changed = self.change_password(password);
        if changed.is_err() {
            *self.password_hash.lock().map_err(|e| e.to_string())? = previous_hash;
            *self.master_key.lock().map_err(|e| e.to_string())? = previous_master;
            *self.user_locked.lock().map_err(|e| e.to_string())? = previous_locked;
            let _ = self.mark_locked(previous_locked);
            if previous_locked {
                vault_key::remove_key_file(&self.key_file_path());
            }
        }
        changed
    }

    fn change_password(&self, password: Option<&str>) -> Result<(), String> {
        let key_path = self.key_file_path();
        atomic_file::remove_backup(&self.file_path)?;

        if let Some(value) = password {
            self.set_session_key(crypto::hash_password(value.trim()), None)?;
            *self.user_locked.lock().map_err(|e| e.to_string())? = true;
            self.mark_locked(true)?;
            self.save_with(atomic_file::write_without_backup)?;
            vault_key::remove_key_file(&key_path);
            return Ok(());
        }

        *self.user_locked.lock().map_err(|e| e.to_string())? = false;

        #[cfg(target_os = "windows")]
        self.store_default_key()?;
        #[cfg(not(target_os = "windows"))]
        {
            *self.password_hash.lock().map_err(|e| e.to_string())? = None;
            *self.master_key.lock().map_err(|e| e.to_string())? = None;
        }

        self.save_with(atomic_file::write_without_backup)?;
        self.mark_locked(false)
    }

    #[cfg(target_os = "windows")]
    fn ensure_default_key(&self) -> Result<(), String> {
        if self.password_hash.lock().map_err(|e| e.to_string())?.is_some() {
            return Ok(());
        }
        self.store_default_key()
    }

    #[cfg(target_os = "windows")]
    fn store_default_key(&self) -> Result<(), String> {
        let master_bytes = self
            .master_key
            .lock()
            .map_err(|e| e.to_string())?
            .clone()
            .unwrap_or_else(vault_key::generate_master_key);
        let device_hash = crypto::fresh_device_hash_candidates()
            .first()
            .cloned()
            .unwrap_or_else(crypto::device_password_hash);
        match vault_key::store_master_key(&self.key_file_path(), &master_bytes, &device_hash) {
            Ok(()) => {
                let hash = vault_key::master_password_hash(&master_bytes);
                self.set_session_key(hash, Some(master_bytes))
            }
            Err(e) => {
                eprintln!("Warning: Failed to write vault key file: {}", e);
                self.set_session_key(device_hash, None)
            }
        }
    }

    pub fn is_user_locked(&self) -> Result<bool, String> {
        let user_locked = self.user_locked.lock().map_err(|e| e.to_string())?;
        Ok(*user_locked)
    }

    pub fn get_all(&self) -> Result<Vec<Account>, String> {
        let accounts = self.accounts.lock().map_err(|e| e.to_string())?;
        Ok(accounts.clone())
    }

    pub fn add(&self, account: Account) -> Result<(), String> {
        let mut accounts = self.accounts.lock().map_err(|e| e.to_string())?;

        if let Some(existing) = accounts.iter_mut().find(|a| a.user_id == account.user_id) {
            if !account.security_token.trim().is_empty() {
                existing.security_token = account.security_token;
            }
            existing.username = account.username;
            existing.valid = account.valid;
            existing.last_use = account.last_use;
            if !account.password.is_empty() {
                existing.password = account.password;
            }
        } else {
            accounts.push(account);
        }

        drop(accounts);
        self.save()
    }

    pub fn remove(&self, user_id: i64) -> Result<bool, String> {
        let mut accounts = self.accounts.lock().map_err(|e| e.to_string())?;
        let initial_len = accounts.len();
        accounts.retain(|a| a.user_id != user_id);
        let removed = accounts.len() < initial_len;

        drop(accounts);
        if removed {
            self.save()?;
        }

        Ok(removed)
    }

    pub fn modify(
        &self,
        user_id: i64,
        change: impl FnOnce(&mut Account),
    ) -> Result<bool, String> {
        let mut accounts = self.accounts.lock().map_err(|e| e.to_string())?;
        let Some(existing) = accounts.iter_mut().find(|a| a.user_id == user_id) else {
            return Ok(false);
        };
        change(existing);
        drop(accounts);
        self.save()?;
        Ok(true)
    }

    pub fn update_details(&self, account: Account) -> Result<bool, String> {
        self.modify(account.user_id, |existing| {
            existing.alias = account.alias;
            existing.description = account.description;
            existing.password = account.password;
            existing.group = account.group;
            existing.fields = account.fields;
        })
    }

    pub fn reorder(&self, user_ids: &[i64]) -> Result<(), String> {
        let mut accounts = self.accounts.lock().map_err(|e| e.to_string())?;

        if accounts.is_empty() || user_ids.is_empty() {
            return Ok(());
        }

        let mut ordered = Vec::with_capacity(accounts.len());

        for user_id in user_ids {
            if let Some(pos) = accounts.iter().position(|a| a.user_id == *user_id) {
                ordered.push(accounts.remove(pos));
            }
        }

        ordered.append(&mut accounts);
        *accounts = ordered;

        drop(accounts);
        self.save()
    }

    fn decode_plain_or_legacy_accounts(data: &[u8]) -> Result<Vec<Account>, String> {
        if let Ok(accounts) = Self::parse_accounts_json(data) {
            return Ok(accounts);
        }

        if let Some(legacy_decrypted) = crypto::try_decrypt_legacy_dpapi(data) {
            return Self::parse_accounts_json(&legacy_decrypted);
        }

        Err("Invalid account data format (failed plaintext and legacy DPAPI decode)".to_string())
    }

    fn decode_accounts_for_load(&self, data: &[u8]) -> Result<Vec<Account>, String> {
        if data.is_empty() {
            return Ok(Vec::new());
        }

        if crypto::is_encrypted(data) {
            let password_hash = self.password_hash.lock().map_err(|e| e.to_string())?;
            let hash = password_hash.as_ref().cloned();
            drop(password_hash);
            let decrypted = if let Some(hash) = hash {
                crypto::decrypt(data, &hash).map_err(|e| format!("Failed to decrypt: {}", e))?
            } else {
                crypto::decrypt(data, &crypto::device_password_hash())
                    .map_err(|_| "Password required for encrypted file".to_string())?
            };
            return Self::parse_accounts_json(&decrypted);
        }

        Self::decode_plain_or_legacy_accounts(data)
    }

    fn decode_accounts_for_import(
        &self,
        data: &[u8],
        import_password: Option<&str>,
        recovery_hashes: &[Vec<u8>],
    ) -> Result<Vec<Account>, String> {
        if data.is_empty() {
            return Ok(Vec::new());
        }

        if crypto::is_encrypted(data) {
            if let Some(password) = import_password {
                let hash = crypto::hash_password(password);
                let decrypted = crypto::decrypt(data, &hash)
                    .map_err(|_| "Import password is incorrect".to_string())?;
                return Self::parse_accounts_json(&decrypted);
            }

            for hash in crypto::fresh_device_hash_candidates()
                .iter()
                .chain(recovery_hashes.iter())
            {
                if let Ok(decrypted) = crypto::decrypt(data, hash) {
                    return Self::parse_accounts_json(&decrypted);
                }
            }

            return Err(IMPORT_PASSWORD_REQUIRED.to_string());
        }

        Self::decode_plain_or_legacy_accounts(data)
    }

    fn parse_accounts_json(data: &[u8]) -> Result<Vec<Account>, String> {
        serde_json::from_slice::<Vec<Account>>(data)
            .map_err(|e| format!("Failed to parse account JSON: {}", e))
    }

    pub fn import_old_account_data(
        &self,
        data: &[u8],
        import_password: Option<&str>,
        recovery_hashes: &[Vec<u8>],
    ) -> Result<OldAccountImportSummary, String> {
        let imported_accounts =
            self.decode_accounts_for_import(data, import_password, recovery_hashes)?;
        let total = imported_accounts.len();
        let mut skipped = 0usize;

        let mut imported_by_user_id: HashMap<i64, Account> = HashMap::new();
        let mut imported_order: Vec<i64> = Vec::new();

        for account in imported_accounts {
            let user_id = account.user_id;
            if user_id <= 0 {
                skipped += 1;
                continue;
            }

            if imported_by_user_id.contains_key(&user_id) {
                skipped += 1;
            } else {
                imported_order.push(user_id);
            }
            imported_by_user_id.insert(user_id, account);
        }

        let mut accounts = self.accounts.lock().map_err(|e| e.to_string())?;
        let mut current_index_by_user_id: HashMap<i64, usize> = accounts
            .iter()
            .enumerate()
            .map(|(idx, account)| (account.user_id, idx))
            .collect();

        let mut added = 0usize;
        let mut replaced = 0usize;

        for user_id in imported_order {
            let Some(account) = imported_by_user_id.remove(&user_id) else {
                continue;
            };
            if let Some(existing_index) = current_index_by_user_id.get(&user_id).copied() {
                accounts[existing_index] = account;
                replaced += 1;
            } else {
                let next_index = accounts.len();
                current_index_by_user_id.insert(user_id, next_index);
                accounts.push(account);
                added += 1;
            }
        }

        let mut seen_user_ids = HashSet::new();
        accounts.retain(|account| seen_user_ids.insert(account.user_id));

        drop(accounts);

        if added > 0 || replaced > 0 {
            self.save()?;
        }

        Ok(OldAccountImportSummary {
            total,
            added,
            replaced,
            skipped,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn unique_test_path(name: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        std::env::temp_dir().join(format!("ram-{name}-{nanos}.json"))
    }

    fn new_test_store(name: &str) -> AccountStore {
        crypto::init();
        AccountStore::new(unique_test_path(name))
    }

    #[test]
    fn account_times_should_be_written_as_utc() {
        let json = serde_json::to_value(Account::default()).unwrap();

        for key in ["LastUse", "LastAttemptedRefresh"] {
            let time = json[key].as_str().unwrap();
            assert!(time.ends_with('Z'), "{key} has no time zone: {time}");
        }
    }

    #[test]
    fn account_times_without_a_zone_should_be_read_as_utc() {
        let read = |time: &str| {
            let json = format!(r#"[{{ "UserID": 1, "LastUse": "{time}" }}]"#);
            let accounts = AccountStore::decode_plain_or_legacy_accounts(json.as_bytes()).unwrap();
            accounts[0].last_use
        };

        assert_eq!(read("2024-03-05T12:34:56.789"), read("2024-03-05T12:34:56.789Z"));
        assert_eq!(read("2024-03-05T12:34:56"), read("2024-03-05T21:34:56+09:00"));
    }

    #[test]
    fn decode_plain_or_legacy_accounts_should_accept_legacy_null_string_fields() {
        let json = br#"
        [
          {
            "Valid": true,
            "SecurityToken": "_|WARNING:-DO-NOT-SHARE",
            "Username": "LegacyUser",
            "LastUse": "2024-03-05T12:34:56",
            "Alias": null,
            "Description": null,
            "Password": null,
            "Group": null,
            "UserID": 12345,
            "Fields": { "Note": null, "Rank": "Admin" },
            "LastAttemptedRefresh": "2024-03-05T12:34:56",
            "BrowserTrackerID": null
          }
        ]
        "#;

        let accounts = AccountStore::decode_plain_or_legacy_accounts(json).unwrap();

        assert_eq!(accounts.len(), 1);
        assert_eq!(accounts[0].alias, "");
        assert_eq!(accounts[0].description, "");
        assert_eq!(accounts[0].password, "");
        assert_eq!(accounts[0].group, "Default");
        assert_eq!(accounts[0].browser_tracker_id, "");
        assert_eq!(accounts[0].fields.get("Note").map(String::as_str), Some(""));
        assert_eq!(
            accounts[0].fields.get("Rank").map(String::as_str),
            Some("Admin")
        );
    }

    #[test]
    fn import_old_account_data_should_accept_current_v4_encrypted_exports() {
        let store = new_test_store("import-current-v4");
        let current = vec![Account::new(
            "_|WARNING:-DO-NOT-SHARE".to_string(),
            "CurrentUser".to_string(),
            67890,
        )];
        let json = serde_json::to_string(&current).unwrap();
        let password = "compatibility-pass";
        let hash = crypto::hash_password(password);
        let encrypted = crypto::encrypt(&json, &hash).unwrap();

        let summary = store
            .import_old_account_data(&encrypted, Some(password), &[])
            .unwrap();
        let imported = store.get_all().unwrap();

        assert_eq!(summary.total, 1);
        assert_eq!(summary.added, 1);
        assert_eq!(summary.replaced, 0);
        assert_eq!(summary.skipped, 0);
        assert_eq!(imported.len(), 1);
        assert_eq!(imported[0].user_id, 67890);
        assert_eq!(imported[0].username, "CurrentUser");

        let _ = fs::remove_file(&store.file_path);
    }

    fn cleanup_store_files(store: &AccountStore) {
        let _ = fs::remove_file(&store.file_path);
        let _ = fs::remove_file(store.file_path.with_extension("json.bak"));
        let _ = fs::remove_file(store.key_file_path());
    }

    fn encrypted_test_vault(hash: &[u8]) -> Vec<u8> {
        let accounts = vec![Account::new(
            "_|WARNING:-DO-NOT-SHARE".to_string(),
            "VaultUser".to_string(),
            13579,
        )];
        let json = serde_json::to_string(&accounts).unwrap();
        crypto::encrypt(&json, hash).unwrap()
    }

    #[test]
    fn needs_password_should_recover_with_extra_candidate_and_back_up() {
        let store = new_test_store("recover-extra-candidate");
        let old_hash = crypto::device_hash_for_identifier("11111111-1111-4111-8111-111111111111");
        fs::write(&store.file_path, encrypted_test_vault(&old_hash)).unwrap();

        let result = store.needs_password(&[old_hash]).unwrap();

        assert!(!result);
        assert_eq!(store.get_all().unwrap().len(), 1);
        assert!(store.file_path.with_extension("json.bak").exists());
        #[cfg(target_os = "windows")]
        assert!(store.key_file_path().exists());

        cleanup_store_files(&store);
    }

    #[test]
    fn needs_password_should_stay_locked_and_keep_file_untouched() {
        let store = new_test_store("stay-locked");
        let unknown_hash = crypto::hash_password("some-unknown-device");
        let original = encrypted_test_vault(&unknown_hash);
        fs::write(&store.file_path, &original).unwrap();

        let result = store.needs_password(&[]).unwrap();

        assert!(result);
        assert_eq!(fs::read(&store.file_path).unwrap(), original);
        assert!(!store.file_path.with_extension("json.bak").exists());

        cleanup_store_files(&store);
    }

    #[test]
    fn save_should_refuse_overwriting_unloaded_vault() {
        let store = new_test_store("save-guard");
        let unknown_hash = crypto::hash_password("another-unknown-device");
        let original = encrypted_test_vault(&unknown_hash);
        fs::write(&store.file_path, &original).unwrap();

        let result = store.save();

        assert!(result.is_err());
        assert_eq!(fs::read(&store.file_path).unwrap(), original);

        cleanup_store_files(&store);
    }

    #[cfg(target_os = "windows")]
    #[test]
    fn rekey_after_identifier_change_should_keep_vault_unlockable() {
        let store = new_test_store("rekey-identifier");
        fs::write(
            &store.file_path,
            encrypted_test_vault(&crypto::device_password_hash()),
        )
        .unwrap();

        assert!(!store.needs_password(&[]).unwrap());
        store
            .rekey_after_identifier_change("22222222-2222-4222-8222-222222222222")
            .unwrap();

        let reopened = AccountStore::new(store.file_path.clone());
        assert!(!reopened.needs_password(&[]).unwrap());
        assert_eq!(reopened.get_all().unwrap().len(), 1);

        cleanup_store_files(&store);
    }

    #[test]
    fn rekey_after_identifier_change_should_fail_on_locked_vault() {
        let store = new_test_store("rekey-locked");
        let unknown_hash = crypto::hash_password("locked-device");
        let original = encrypted_test_vault(&unknown_hash);
        fs::write(&store.file_path, &original).unwrap();

        let result = store.rekey_after_identifier_change("33333333-3333-4333-8333-333333333333");

        assert!(result.is_err());
        assert_eq!(fs::read(&store.file_path).unwrap(), original);

        cleanup_store_files(&store);
    }

    #[test]
    fn set_password_should_remove_key_file_and_require_password() {
        let store = new_test_store("set-password");
        store
            .add(Account::new(
                "_|WARNING:-DO-NOT-SHARE".to_string(),
                "PassUser".to_string(),
                24680,
            ))
            .unwrap();
        store.set_password(Some("super-secret-pass")).unwrap();

        assert!(!store.key_file_path().exists());

        let reopened = AccountStore::new(store.file_path.clone());
        assert!(reopened.needs_password(&[]).unwrap());
        reopened.load_with_password("super-secret-pass").unwrap();
        assert_eq!(reopened.get_all().unwrap().len(), 1);

        cleanup_store_files(&store);
    }

    #[test]
    fn import_old_account_data_should_accept_current_v4_plain_exports() {
        let store = new_test_store("import-current-v4-plain");
        let current = vec![Account::new(
            "_|WARNING:-DO-NOT-SHARE".to_string(),
            "PlainUser".to_string(),
            24680,
        )];
        let json = serde_json::to_vec(&current).unwrap();

        let summary = store.import_old_account_data(&json, None, &[]).unwrap();
        let imported = store.get_all().unwrap();

        assert_eq!(summary.total, 1);
        assert_eq!(summary.added, 1);
        assert_eq!(summary.replaced, 0);
        assert_eq!(summary.skipped, 0);
        assert_eq!(imported.len(), 1);
        assert_eq!(imported[0].user_id, 24680);
        assert_eq!(imported[0].username, "PlainUser");

        let _ = fs::remove_file(&store.file_path);
    }

    #[test]
    fn import_old_account_data_should_accept_default_encrypted_v4_exports() {
        let store = new_test_store("import-default-v4");
        let encrypted = encrypted_test_vault(&crypto::device_password_hash());

        let summary = store
            .import_old_account_data(&encrypted, None, &[])
            .unwrap();
        let imported = store.get_all().unwrap();

        assert_eq!(summary.total, 1);
        assert_eq!(summary.added, 1);
        assert_eq!(summary.replaced, 0);
        assert_eq!(summary.skipped, 0);
        assert_eq!(imported.len(), 1);
        assert_eq!(imported[0].user_id, 13579);

        cleanup_store_files(&store);
    }

    #[test]
    fn import_old_account_data_should_accept_recovery_encrypted_v4_exports() {
        let store = new_test_store("import-recovery-v4");
        let recovery_hash =
            crypto::device_hash_for_identifier("11111111-1111-4111-8111-111111111111");
        assert!(!crypto::fresh_device_hash_candidates().contains(&recovery_hash));
        let encrypted = encrypted_test_vault(&recovery_hash);

        let summary = store
            .import_old_account_data(&encrypted, None, &[recovery_hash])
            .unwrap();
        let imported = store.get_all().unwrap();

        assert_eq!(summary.total, 1);
        assert_eq!(summary.added, 1);
        assert_eq!(summary.replaced, 0);
        assert_eq!(summary.skipped, 0);
        assert_eq!(imported.len(), 1);
        assert_eq!(imported[0].user_id, 13579);

        cleanup_store_files(&store);
    }

    fn sample(user_id: i64, cookie: &str) -> Account {
        Account::new(cookie.to_string(), format!("user{user_id}"), user_id)
    }

    fn cleanup(store: &AccountStore) {
        let _ = fs::remove_file(&store.file_path);
        let _ = atomic_file::remove_backup(&store.file_path);
        vault_key::remove_key_file(&store.key_file_path());
        let stem = store.file_path.file_stem().unwrap().to_string_lossy().into_owned();
        for entry in fs::read_dir(std::env::temp_dir()).unwrap().flatten() {
            if entry.file_name().to_string_lossy().starts_with(&format!("{stem}.replaced-")) {
                let _ = fs::remove_file(entry.path());
            }
        }
    }

    #[test]
    fn adding_a_known_account_without_cookie_keeps_the_stored_one() {
        let store = new_test_store("keep-cookie");
        store.add(sample(1, "cookie")).unwrap();
        store.add(sample(1, "")).unwrap();
        assert_eq!(store.get_all().unwrap()[0].security_token, "cookie");
        store.add(sample(1, "newer")).unwrap();
        assert_eq!(store.get_all().unwrap()[0].security_token, "newer");
        cleanup(&store);
    }

    #[test]
    fn details_from_a_stale_copy_never_restore_an_old_cookie() {
        let store = new_test_store("stale-copy");
        store.add(sample(1, "old")).unwrap();
        let mut stale = store.get_all().unwrap()[0].clone();
        store.modify(1, |a| a.security_token = "rotated".into()).unwrap();
        stale.alias = "Main".into();
        store.update_details(stale).unwrap();
        let account = store.get_all().unwrap()[0].clone();
        assert_eq!((account.alias.as_str(), account.security_token.as_str()), ("Main", "rotated"));
        cleanup(&store);
    }

    fn two_saves(name: &str, password: Option<&str>) -> AccountStore {
        let store = new_test_store(name);
        store.set_password(password).unwrap();
        store.add(sample(1, "one")).unwrap();
        store.add(sample(2, "two")).unwrap();
        store
    }

    #[cfg(target_os = "windows")]
    #[test]
    fn a_damaged_vault_offers_its_backup_and_is_never_replaced_silently() {
        for damaged in [Vec::new(), vec![0u8; 400], b"half".to_vec()] {
            let store = two_saves("damaged", None);
            let full = fs::read(&store.file_path).unwrap();
            let broken = if damaged == b"half" { full[..full.len() / 2].to_vec() } else { damaged };
            fs::write(&store.file_path, &broken).unwrap();

            let reopened = AccountStore::new(store.file_path.clone());
            assert_eq!(reopened.needs_password(&[]), Ok(true));
            assert_eq!(fs::read(&store.file_path).unwrap(), broken);
            assert!(reopened.add(sample(9, "new")).is_err());
            assert!(reopened.set_password(None).is_err());
            assert_eq!(reopened.backup_offer(None, &[]).unwrap().unwrap().accounts, 1);
            reopened.restore_backup(None, &[]).unwrap();
            assert_eq!(reopened.get_all().unwrap().len(), 1);
            cleanup(&reopened);
        }
    }

    #[test]
    fn a_damaged_password_vault_restores_with_its_password_only() {
        let store = two_saves("damaged-password", Some("long enough"));
        let full = fs::read(&store.file_path).unwrap();
        fs::write(&store.file_path, &full[..full.len() / 2]).unwrap();
        let reopened = AccountStore::new(store.file_path.clone());
        assert!(reopened.load_with_password("long enough").is_err());
        assert_eq!(reopened.backup_offer(None, &[]), Ok(None));
        assert_eq!(reopened.backup_offer(Some("wrong one"), &[]), Ok(None));
        reopened.restore_backup(Some("long enough"), &[]).unwrap();
        assert_eq!(reopened.get_all().unwrap().len(), 1);
        cleanup(&reopened);
    }

    #[cfg(target_os = "windows")]
    #[test]
    fn a_device_backup_never_opens_a_password_vault() {
        let device = two_saves("device-copy", None);
        let old = fs::read(&device.file_path).unwrap();
        let store = two_saves("lock-kept", Some("long enough"));
        fs::write(atomic_file::backup_path(&store.file_path), &old).unwrap();
        fs::write(&store.file_path, b"").unwrap();
        let reopened = AccountStore::new(store.file_path.clone());
        assert_eq!(reopened.needs_password(&[]), Ok(true));
        assert_eq!(reopened.backup_offer(None, &[]), Ok(None));
        cleanup(&device);
        cleanup(&reopened);
    }

    #[test]
    fn a_failed_password_change_keeps_the_old_protection() {
        let store = two_saves("failed-change", None);
        let blocked = store.file_path.with_file_name(format!(
            "{}.tmp",
            store.file_path.file_name().unwrap().to_string_lossy()
        ));
        fs::create_dir(&blocked).unwrap();
        assert!(store.set_password(Some("long enough")).is_err());
        fs::remove_dir(&blocked).unwrap();
        assert_eq!(store.is_user_locked(), Ok(false));
        store.add(sample(3, "three")).unwrap();
        let reopened = AccountStore::new(store.file_path.clone());
        assert_eq!(reopened.needs_password(&[]), Ok(false));
        assert_eq!(reopened.get_all().unwrap().len(), 3);
        cleanup(&reopened);
    }

    #[test]
    fn setting_a_password_leaves_no_openable_copy() {
        let store = new_test_store("no-copy");
        store.set_password(None).unwrap();
        store.add(sample(1, "one")).unwrap();
        store.add(sample(2, "two")).unwrap();
        store.set_password(Some("long enough")).unwrap();
        assert!(!atomic_file::backup_path(&store.file_path).exists());
        assert!(!store.key_file_path().exists());
        let reopened = AccountStore::new(store.file_path.clone());
        assert_eq!(reopened.needs_password(&[]), Ok(true));
        cleanup(&store);
    }

    #[cfg(target_os = "windows")]
    #[test]
    fn an_older_install_gets_a_key_backup_on_its_next_start() {
        let store = two_saves("key-backup", None);
        let key = store.key_file_path();
        fs::remove_file(atomic_file::backup_path(&key)).unwrap();
        let updated = AccountStore::new(store.file_path.clone());
        assert_eq!(updated.needs_password(&[]), Ok(false));
        fs::write(&key, vec![0u8; 200]).unwrap();
        let reopened = AccountStore::new(store.file_path.clone());
        assert_eq!(reopened.needs_password(&[]), Ok(false));
        assert_eq!(reopened.get_all().unwrap().len(), 2);
        cleanup(&reopened);
    }

    #[test]
    fn a_new_list_without_setup_still_offers_its_backup() {
        let store = new_test_store("start-over");
        store.load().unwrap();
        store.add(sample(1, "one")).unwrap();
        store.add(sample(2, "two")).unwrap();
        fs::write(&store.file_path, b"").unwrap();
        let reopened = AccountStore::new(store.file_path.clone());
        assert_eq!(reopened.needs_password(&[]), Ok(true));
        assert_eq!(reopened.backup_offer(None, &[]).unwrap().unwrap().accounts, 1);
        cleanup(&reopened);
    }

    #[cfg(target_os = "windows")]
    #[test]
    fn a_password_is_not_set_while_an_open_copy_cannot_be_removed() {
        use std::os::windows::fs::OpenOptionsExt;
        let store = two_saves("held-copy", None);
        let held = fs::OpenOptions::new()
            .read(true)
            .share_mode(1)
            .open(atomic_file::backup_path(&store.file_path))
            .unwrap();
        assert!(store.set_password(Some("long enough")).is_err());
        assert_eq!(store.is_user_locked(), Ok(false));
        drop(held);
        store.set_password(Some("long enough")).unwrap();
        cleanup(&store);
    }

    #[test]
    fn a_plain_file_is_never_kept_as_backup() {
        let path = unique_test_path("plain");
        crypto::init();
        let plain = serde_json::to_vec(&vec![sample(1, "secret-cookie")]).unwrap();
        fs::write(&path, plain).unwrap();
        let store = AccountStore::new(path);
        store.load().unwrap();
        assert!(crypto::is_encrypted(&fs::read(&store.file_path).unwrap()));
        assert!(!atomic_file::backup_path(&store.file_path).exists());
        cleanup(&store);
    }

    #[cfg(target_os = "windows")]
    #[test]
    fn opening_a_copied_in_vault_keeps_the_previous_list() {
        let foreign = two_saves("copied-in", Some("long enough"));
        let store = two_saves("own-list", None);
        fs::copy(&foreign.file_path, &store.file_path).unwrap();
        let reopened = AccountStore::new(store.file_path.clone());
        reopened.load_with_password("long enough").unwrap();
        assert!(!atomic_file::backup_path(&store.file_path).exists());
        let stem = store.file_path.file_stem().unwrap().to_string_lossy().into_owned();
        let kept = fs::read_dir(std::env::temp_dir()).unwrap().flatten().any(|entry| {
            entry.file_name().to_string_lossy().starts_with(&format!("{stem}.replaced-"))
        });
        assert!(kept);
        cleanup(&foreign);
        cleanup(&reopened);
    }

    #[test]
    fn a_damaged_plain_file_is_kept_encrypted() {
        let store = two_saves("plain-kept", None);
        let damaged = b"[{\"SecurityToken\":\"secret-cookie\xff\"";
        fs::write(&store.file_path, damaged).unwrap();
        let reopened = AccountStore::new(store.file_path.clone());
        assert_eq!(reopened.needs_password(&[]), Ok(true));
        reopened.restore_backup(None, &[]).unwrap();
        let stem = store.file_path.file_stem().unwrap().to_string_lossy().into_owned();
        let kept: Vec<_> = fs::read_dir(std::env::temp_dir())
            .unwrap()
            .flatten()
            .filter(|entry| entry.file_name().to_string_lossy().starts_with(&format!("{stem}.replaced-")))
            .collect();
        assert_eq!(kept.len(), 1);
        let copy = fs::read(kept[0].path()).unwrap();
        let hash = reopened.password_hash.lock().unwrap().clone().unwrap();
        assert_eq!(crypto::decrypt(&copy, &hash).unwrap(), damaged);
        cleanup(&reopened);
    }

    #[test]
    fn a_save_during_a_password_change_leaves_no_old_copy() {
        let store = two_saves("password-race", None);
        let backup = atomic_file::backup_path(&store.file_path);
        assert!(backup.exists());
        std::thread::scope(|scope| {
            let accounts = store.accounts.lock().unwrap();
            let save = scope.spawn(|| store.save());
            std::thread::sleep(std::time::Duration::from_millis(200));
            let change = scope.spawn(|| store.set_password(Some("password123")));
            std::thread::sleep(std::time::Duration::from_millis(200));
            drop(accounts);
            save.join().unwrap().unwrap();
            change.join().unwrap().unwrap();
        });
        if backup.exists() {
            let copy = fs::read(&backup).unwrap();
            assert!(crypto::decrypt(&copy, &crypto::hash_password("password123")).is_ok());
        }
        cleanup(&store);
    }
}
