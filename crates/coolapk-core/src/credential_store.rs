//! 登录凭据的本地加密存储。
//!
//! 账户库 `accounts.json` 里的 Cookie 等价于账号密码：拿到它就能以该账号身份
//! 调用所有接口。明文落盘意味着任何能读取用户目录的程序都能直接冒用账号，
//! 因此统一在写入前用 Windows DPAPI（`CryptProtectData`）加密，读取时再解开。
//!
//! 这里选 DPAPI 而不是 stronghold 的原因：DPAPI 的密钥由 Windows 按「当前用户 +
//! 当前机器」派生并托管在系统里，应用不需要额外的主密码、密钥文件或解锁步骤，
//! 换用户或换机器后密文自然失效——这正是桌面客户端需要的安全边界。stronghold
//! 需要用户额外设主密码或让应用自己保管密钥文件，安全性反而不如系统托管。
//!
//! 兼容策略：历史上写入的明文 Cookie 不做强制迁移，读取时按原文使用，
//! 下一次保存账户库时会自动转成密文；解不开的密文原样保留在文件里，
//! 不会被静默删除（用户重新登录即可覆盖）。

/// 密文在 JSON 里的前缀，用于区分历史明文与 DPAPI 密文。
const PREFIX: &str = "dpapi:";

/// 判断账户库里存的是否已是密文。
pub fn is_protected(value: &str) -> bool {
    value.starts_with(PREFIX)
}

/// 加密一段凭据；空串与已加密的值原样返回，便于重复调用不产生副作用。
pub fn protect(plain: &str) -> Result<String, String> {
    if plain.is_empty() || is_protected(plain) {
        return Ok(plain.to_string());
    }
    #[cfg(windows)]
    {
        imp::protect(plain).map(|sealed| format!("{PREFIX}{sealed}"))
    }
    #[cfg(not(windows))]
    {
        // 本项目只发布 Windows 版本；其他平台上保持明文，避免无谓地破坏数据。
        Ok(plain.to_string())
    }
}

/// 解密一段凭据；明文原样返回，因此可以安全地作用在任意版本的账户库上。
pub fn unprotect(stored: &str) -> Result<String, String> {
    if !is_protected(stored) {
        return Ok(stored.to_string());
    }
    #[cfg(windows)]
    {
        imp::unprotect(&stored[PREFIX.len()..])
    }
    #[cfg(not(windows))]
    {
        Err("当前平台不支持解密 Windows DPAPI 凭据".to_string())
    }
}

/// 加密账户库根对象里所有账户的 `cookie` 字段（就地修改）。
pub fn protect_accounts_root(root: &mut serde_json::Value) {
    let Some(accounts) = root.get_mut("accounts").and_then(|value| value.as_array_mut()) else {
        return;
    };
    for account in accounts.iter_mut() {
        let Some(cookie) = account
            .get("cookie")
            .and_then(|value| value.as_str())
            .map(str::to_owned)
        else {
            continue;
        };
        if cookie.is_empty() || is_protected(&cookie) {
            continue;
        }
        if let Ok(sealed) = protect(&cookie) {
            account["cookie"] = serde_json::Value::String(sealed);
        }
    }
}

/// 解密账户库根对象里所有账户的 `cookie` 字段（就地修改）。
///
/// 解密失败时保留密文而不是清空：清空会让用户误以为账号被删，
/// 保留原样则在下一次登录后自然被覆盖。
pub fn unprotect_accounts_root(root: &mut serde_json::Value) {
    let Some(accounts) = root.get_mut("accounts").and_then(|value| value.as_array_mut()) else {
        return;
    };
    for account in accounts.iter_mut() {
        let Some(stored) = account
            .get("cookie")
            .and_then(|value| value.as_str())
            .map(str::to_owned)
        else {
            continue;
        };
        if !is_protected(&stored) {
            continue;
        }
        if let Ok(plain) = unprotect(&stored) {
            account["cookie"] = serde_json::Value::String(plain);
        }
    }
}

#[cfg(windows)]
mod imp {
    use base64::{Engine as _, engine::general_purpose::STANDARD as BASE64};
    use windows::Win32::Foundation::{HLOCAL, LocalFree};
    use windows::Win32::Security::Cryptography::{
        CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB, CryptProtectData, CryptUnprotectData,
    };
    use windows::core::HSTRING;

    /// 写进密文描述的信息，方便在凭据管理器排查归属。
    const DESCRIPTION: &str = "coolapk.windows 登录凭据";

    fn blob(bytes: &[u8]) -> CRYPT_INTEGER_BLOB {
        CRYPT_INTEGER_BLOB {
            cbData: bytes.len() as u32,
            pbData: bytes.as_ptr() as *mut u8,
        }
    }

    /// 把 DPAPI 分配的缓冲区复制出来并归还给系统，避免内存泄漏。
    fn take(out: CRYPT_INTEGER_BLOB) -> Result<Vec<u8>, String> {
        if out.pbData.is_null() || out.cbData == 0 {
            return Err("DPAPI 没有返回数据".to_string());
        }
        let bytes =
            unsafe { std::slice::from_raw_parts(out.pbData, out.cbData as usize) }.to_vec();
        unsafe {
            let _ = LocalFree(Some(HLOCAL(out.pbData as *mut _)));
        }
        Ok(bytes)
    }

    pub fn protect(plain: &str) -> Result<String, String> {
        let input = blob(plain.as_bytes());
        let description = HSTRING::from(DESCRIPTION);
        let mut out = CRYPT_INTEGER_BLOB::default();
        let result = unsafe {
            CryptProtectData(
                &input,
                &description,
                None,
                None,
                None,
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut out,
            )
        };
        result.map_err(|error| format!("DPAPI 加密失败：{error}"))?;
        Ok(BASE64.encode(take(out)?))
    }

    pub fn unprotect(sealed: &str) -> Result<String, String> {
        let raw = BASE64
            .decode(sealed)
            .map_err(|_| "凭据密文格式无效".to_string())?;
        let input = blob(&raw);
        let mut out = CRYPT_INTEGER_BLOB::default();
        let result = unsafe {
            CryptUnprotectData(
                &input,
                None,
                None,
                None,
                None,
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut out,
            )
        };
        result.map_err(|error| {
            format!("DPAPI 解密失败（凭据可能来自其他 Windows 用户或机器）：{error}")
        })?;
        String::from_utf8(take(out)?).map_err(|_| "解密的凭据不是有效文本".to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn plaintext_values_are_left_untouched() {
        assert!(!is_protected("SESSID=abc; uid=1"));
        assert_eq!(unprotect("SESSID=abc; uid=1").unwrap(), "SESSID=abc; uid=1");
        assert_eq!(protect("").unwrap(), "");
    }

    #[cfg(windows)]
    #[test]
    fn round_trips_through_dpapi() {
        let secret = "SESSID=round-trip; uid=10086; token=中文";
        let sealed = protect(secret).unwrap();
        assert!(is_protected(&sealed), "加密结果应带 dpapi: 前缀");
        assert!(!sealed.contains("SESSID="), "密文里不应出现凭据原文");
        assert_eq!(unprotect(&sealed).unwrap(), secret);
        assert_eq!(protect(&sealed).unwrap(), sealed, "重复加密必须保持不变");
    }

    #[cfg(windows)]
    #[test]
    fn garbage_ciphertext_is_reported_not_swallowed() {
        assert!(unprotect("dpapi:not-base64!!!").is_err());
    }

    #[test]
    fn accounts_root_round_trips_and_keeps_other_fields() {
        let mut root = json!({
            "lastLoginUid": "10086",
            "generatedGuestDeviceId": "DUguest",
            "accounts": [
                { "uid": "10086", "username": "测试用户", "userAvatar": "", "cookie": "SESSID=abc; uid=10086" },
                { "uid": "10087", "username": "空凭据", "userAvatar": "", "cookie": "" }
            ]
        });
        protect_accounts_root(&mut root);
        #[cfg(windows)]
        assert!(
            root["accounts"][0]["cookie"]
                .as_str()
                .unwrap()
                .starts_with("dpapi:"),
            "Windows 上写盘前必须已经是密文"
        );
        assert_eq!(root["accounts"][1]["cookie"].as_str(), Some(""), "空凭据不应被加密");

        unprotect_accounts_root(&mut root);
        assert_eq!(
            root["accounts"][0]["cookie"].as_str(),
            Some("SESSID=abc; uid=10086"),
            "读回后应恢复成可直接使用的明文"
        );
        assert_eq!(root["lastLoginUid"].as_str(), Some("10086"));
        assert_eq!(root["generatedGuestDeviceId"].as_str(), Some("DUguest"));
    }

    #[test]
    fn undecryptable_entries_survive_a_save_cycle() {
        let mut root = json!({
            "accounts": [{ "uid": "1", "cookie": "dpapi:broken-blob" }]
        });
        unprotect_accounts_root(&mut root);
        assert_eq!(
            root["accounts"][0]["cookie"].as_str(),
            Some("dpapi:broken-blob"),
            "解不开的密文必须原样保留，不能静默清空"
        );
        protect_accounts_root(&mut root);
        assert_eq!(
            root["accounts"][0]["cookie"].as_str(),
            Some("dpapi:broken-blob"),
            "已经是密文的值不应被二次加密"
        );
    }
}
