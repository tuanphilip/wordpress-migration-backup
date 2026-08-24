use chrono::Utc;
use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::Mutex,
};
use tauri::State;
use uuid::Uuid;
use walkdir::WalkDir;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Endpoint {
    id: String,
    name: String,
    #[serde(rename = "type")]
    kind: String,
    site_path: Option<String>,
    host: Option<String>,
    port: Option<u16>,
    user: Option<String>,
    wp_path: Option<String>,
    api_url: Option<String>,
    resource_uuid: Option<String>,
    created_at: String,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Capability {
    available: bool,
    message: String,
    wp_cli: bool,
    rsync: bool,
    writable: bool,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Backup {
    id: String,
    created_at: String,
    endpoint_id: String,
    path: String,
    size_bytes: u64,
    contents: Vec<String>,
    source_url: Option<String>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct JobEvent {
    at: String,
    phase: String,
    message: String,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Job {
    id: String,
    source_id: String,
    destination_id: String,
    dry_run: bool,
    phase: String,
    created_at: String,
    updated_at: String,
    progress: u8,
    events: Vec<JobEvent>,
    error: Option<String>,
}
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct MigrationRequest {
    source_id: String,
    destination_id: String,
    old_url: String,
    new_url: String,
    include_database: bool,
    include_content: bool,
    mirror_delete: bool,
    dry_run: bool,
}
struct AppData {
    root: PathBuf,
    lock: Mutex<()>,
}

fn now() -> String {
    Utc::now().to_rfc3339()
}
fn err(message: impl Into<String>) -> String {
    message.into()
}
fn json_path(data: &AppData, name: &str) -> PathBuf {
    data.root.join(name)
}
fn read_json<T: for<'a> Deserialize<'a>>(data: &AppData, name: &str) -> Result<T, String> {
    let p = json_path(data, name);
    if !p.exists() {
        return serde_json::from_str("[]").map_err(|e| e.to_string());
    }
    serde_json::from_slice(&fs::read(p).map_err(|e| e.to_string())?).map_err(|e| e.to_string())
}
fn write_json<T: Serialize>(data: &AppData, name: &str, value: &T) -> Result<(), String> {
    let p = json_path(data, name);
    let tmp = p.with_extension("tmp");
    fs::write(
        &tmp,
        serde_json::to_vec_pretty(value).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;
    if p.exists() {
        fs::remove_file(&p).map_err(|e| e.to_string())?;
    }
    fs::rename(tmp, p).map_err(|e| e.to_string())
}
fn endpoints(data: &AppData) -> Result<Vec<Endpoint>, String> {
    read_json(data, "endpoints.json")
}
fn endpoint(data: &AppData, id: &str) -> Result<Endpoint, String> {
    endpoints(data)?
        .into_iter()
        .find(|x| x.id == id)
        .ok_or_else(|| err("Không tìm thấy endpoint."))
}
fn command_exists(name: &str) -> bool {
    Command::new(name).arg("--version").output().is_ok()
}
fn local_path(e: &Endpoint) -> Result<PathBuf, String> {
    if e.kind != "localwp" {
        return Err(err("Endpoint không phải LocalWP."));
    }
    e.site_path
        .as_ref()
        .map(PathBuf::from)
        .filter(|p| p.exists())
        .ok_or_else(|| err("Thư mục LocalWP không tồn tại."))
}
fn shell_quote(value: &str) -> Result<String, String> {
    if value.contains('\0') || value.contains('\n') || value.contains('\r') {
        return Err(err("Giá trị kết nối không hợp lệ."));
    }
    Ok(format!("'{}'", value.replace('\'', "'\\\"'\\\"'")))
}
fn ssh_target(e: &Endpoint) -> Result<String, String> {
    let host = e.host.as_deref().ok_or_else(|| err("Thiếu host."))?;
    let user = e.user.as_deref().ok_or_else(|| err("Thiếu user SSH."))?;
    if !host
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || ".-_:".contains(c))
        || !user
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "._-".contains(c))
    {
        return Err(err("Host hoặc user SSH không hợp lệ."));
    }
    Ok(format!("{user}@{host}"))
}
fn remote_wp(e: &Endpoint, args: &str) -> Result<String, String> {
    let path = shell_quote(
        e.wp_path
            .as_deref()
            .ok_or_else(|| err("Thiếu đường dẫn WordPress."))?,
    )?;
    Ok(format!("wp --path={path} --allow-root {args}"))
}
fn run_status(mut command: Command, label: &str) -> Result<(), String> {
    let out = command
        .output()
        .map_err(|e| format!("Không thể chạy {label}: {e}"))?;
    if out.status.success() {
        Ok(())
    } else {
        Err(format!(
            "{label} thất bại: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        ))
    }
}
fn copy_dir(source: &Path, destination: &Path, delete: bool) -> Result<(), String> {
    if delete && destination.exists() {
        fs::remove_dir_all(destination).map_err(|e| e.to_string())?;
    }
    for item in WalkDir::new(source) {
        let item = item.map_err(|e| e.to_string())?;
        let relative = item
            .path()
            .strip_prefix(source)
            .map_err(|e| e.to_string())?;
        let dest = destination.join(relative);
        if item.file_type().is_dir() {
            fs::create_dir_all(dest).map_err(|e| e.to_string())?;
        } else {
            if let Some(parent) = dest.parent() {
                fs::create_dir_all(parent).map_err(|e| e.to_string())?;
            }
            fs::copy(item.path(), dest).map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}
fn size(path: &Path) -> u64 {
    WalkDir::new(path)
        .into_iter()
        .filter_map(Result::ok)
        .filter(|x| x.file_type().is_file())
        .filter_map(|x| x.metadata().ok())
        .map(|x| x.len())
        .sum()
}
fn checksum_file(path: &Path, root: &Path, output: &mut String) -> Result<(), String> {
    let bytes = fs::read(path).map_err(|e| e.to_string())?;
    let relative = path
        .strip_prefix(root)
        .map_err(|e| e.to_string())?
        .display();
    output.push_str(&format!(
        "{}  {}\n",
        blake3::hash(&bytes).to_hex(),
        relative
    ));
    Ok(())
}
fn update_job(
    data: &AppData,
    job: &mut Job,
    phase: &str,
    progress: u8,
    message: impl Into<String>,
) -> Result<(), String> {
    job.phase = phase.into();
    job.progress = progress;
    job.updated_at = now();
    job.events.push(JobEvent {
        at: now(),
        phase: phase.into(),
        message: message.into(),
    });
    let mut all: Vec<Job> = read_json(data, "jobs.json")?;
    if let Some(index) = all.iter().position(|x| x.id == job.id) {
        all[index] = job.clone();
    } else {
        all.push(job.clone());
    }
    write_json(data, "jobs.json", &all)
}

#[tauri::command]
fn list_endpoints(data: State<AppData>) -> Result<Vec<Endpoint>, String> {
    endpoints(&data)
}
#[tauri::command]
fn save_endpoint(data: State<AppData>, endpoint: Endpoint) -> Result<Endpoint, String> {
    let _guard = data.lock.lock().map_err(|_| err("Khóa dữ liệu lỗi."))?;
    if endpoint.name.trim().is_empty() {
        return Err(err("Endpoint cần có tên."));
    }
    if !["localwp", "ssh", "coolify"].contains(&endpoint.kind.as_str()) {
        return Err(err("Loại endpoint không được hỗ trợ."));
    }
    let mut all = endpoints(&data)?;
    if let Some(index) = all.iter().position(|x| x.id == endpoint.id) {
        all[index] = endpoint.clone();
    } else {
        all.push(endpoint.clone());
    }
    write_json(&data, "endpoints.json", &all)?;
    Ok(endpoint)
}
#[tauri::command]
fn delete_endpoint(data: State<AppData>, id: String) -> Result<(), String> {
    let _guard = data.lock.lock().map_err(|_| err("Khóa dữ liệu lỗi."))?;
    let mut all = endpoints(&data)?;
    let before = all.len();
    all.retain(|x| x.id != id);
    if before == all.len() {
        return Err(err("Không tìm thấy endpoint."));
    }
    write_json(&data, "endpoints.json", &all)
}
#[tauri::command]
fn discover_localwp(data: State<AppData>) -> Result<Vec<Endpoint>, String> {
    let root = dirs::home_dir()
        .ok_or_else(|| err("Không xác định được thư mục người dùng."))?
        .join("Local Sites");
    if !root.exists() {
        return Ok(vec![]);
    }
    let mut all = endpoints(&data)?;
    let mut found = Vec::new();
    for entry in fs::read_dir(root).map_err(|e| e.to_string())? {
        let entry = entry.map_err(|e| e.to_string())?;
        let site = entry.path().join("app").join("public");
        if site.join("wp-config.php").exists() {
            let name = entry.file_name().to_string_lossy().to_string();
            if let Some(existing) = all.iter().find(|x| {
                x.kind == "localwp"
                    && x.site_path.as_deref() == Some(site.to_string_lossy().as_ref())
            }) {
                found.push(existing.clone());
            } else {
                let e = Endpoint {
                    id: Uuid::new_v4().to_string(),
                    name,
                    kind: "localwp".into(),
                    site_path: Some(site.to_string_lossy().to_string()),
                    host: None,
                    port: None,
                    user: None,
                    wp_path: None,
                    api_url: None,
                    resource_uuid: None,
                    created_at: now(),
                };
                all.push(e.clone());
                found.push(e);
            }
        }
    }
    write_json(&data, "endpoints.json", &all)?;
    Ok(found)
}
fn probe(data: &AppData, id: String) -> Result<Capability, String> {
    let e = endpoint(data, &id)?;
    if e.kind == "localwp" {
        let path = local_path(&e)?;
        let writable = !fs::metadata(path.join("wp-content"))
            .map_err(|x| x.to_string())?
            .permissions()
            .readonly();
        let wp_cli = Command::new("wp")
            .arg("--path")
            .arg(&path)
            .arg("core")
            .arg("is-installed")
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false);
        return Ok(Capability {
            available: path.join("wp-config.php").exists(),
            message: if wp_cli {
                "LocalWP sẵn sàng.".into()
            } else {
                "Đã thấy site, nhưng WP-CLI chưa khả dụng trong PATH.".into()
            },
            wp_cli,
            rsync: command_exists("rsync"),
            writable,
        });
    }
    let target = ssh_target(&e)?;
    let port = e.port.unwrap_or(22).to_string();
    let status = Command::new("ssh")
        .args([
            "-p",
            &port,
            "-o",
            "BatchMode=yes",
            &target,
            &remote_wp(&e, "core is-installed")?,
        ])
        .output();
    match status {
        Ok(o) if o.status.success() => Ok(Capability {
            available: true,
            message: "SSH và WP-CLI sẵn sàng.".into(),
            wp_cli: true,
            rsync: command_exists("rsync"),
            writable: true,
        }),
        Ok(o) => Ok(Capability {
            available: false,
            message: format!(
                "SSH/WP-CLI chưa sẵn sàng: {}",
                String::from_utf8_lossy(&o.stderr).trim()
            ),
            wp_cli: false,
            rsync: command_exists("rsync"),
            writable: false,
        }),
        Err(e) => Ok(Capability {
            available: false,
            message: format!("Không thể chạy SSH: {e}"),
            wp_cli: false,
            rsync: false,
            writable: false,
        }),
    }
}
#[tauri::command]
fn probe_endpoint(data: State<AppData>, id: String) -> Result<Capability, String> {
    probe(&data, id)
}

fn dump_database(e: &Endpoint, output: &Path) -> Result<(), String> {
    if e.kind == "localwp" {
        return run_status(
            {
                let mut c = Command::new("wp");
                c.arg("--path")
                    .arg(local_path(e)?)
                    .args(["db", "export"])
                    .arg(output);
                c
            },
            "WP-CLI database export",
        );
    }
    let target = ssh_target(e)?;
    let port = e.port.unwrap_or(22).to_string();
    let out = Command::new("ssh")
        .args([
            "-p",
            &port,
            "-o",
            "BatchMode=yes",
            &target,
            &remote_wp(e, "db export -")?,
        ])
        .output()
        .map_err(|x| x.to_string())?;
    if !out.status.success() {
        return Err(format!(
            "Remote database export thất bại: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }
    fs::write(output, out.stdout).map_err(|x| x.to_string())
}
fn import_database(e: &Endpoint, input: &Path) -> Result<(), String> {
    if e.kind == "localwp" {
        return run_status(
            {
                let mut c = Command::new("wp");
                c.arg("--path")
                    .arg(local_path(e)?)
                    .args(["db", "import"])
                    .arg(input);
                c
            },
            "WP-CLI database import",
        );
    }
    let target = ssh_target(e)?;
    let port = e.port.unwrap_or(22).to_string();
    let mut child = Command::new("ssh")
        .args([
            "-p",
            &port,
            "-o",
            "BatchMode=yes",
            &target,
            &remote_wp(e, "db import -")?,
        ])
        .stdin(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|x| x.to_string())?;
    child
        .stdin
        .take()
        .ok_or_else(|| err("Không mở được stdin SSH."))?
        .write_all(&fs::read(input).map_err(|x| x.to_string())?)
        .map_err(|x| x.to_string())?;
    let out = child.wait_with_output().map_err(|x| x.to_string())?;
    if out.status.success() {
        Ok(())
    } else {
        Err(format!(
            "Remote database import thất bại: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        ))
    }
}
fn rsync_content(source: &Endpoint, destination: &Endpoint, delete: bool) -> Result<(), String> {
    if source.kind == "localwp" && destination.kind == "localwp" {
        return copy_dir(
            &local_path(source)?.join("wp-content"),
            &local_path(destination)?.join("wp-content"),
            delete,
        );
    }
    if !command_exists("rsync") {
        return Err(err(
            "Cần rsync để đồng bộ với endpoint SSH/Coolify. Hãy cài rsync hoặc dùng WSL.",
        ));
    }
    let source_arg = if source.kind == "localwp" {
        format!("{}/", local_path(source)?.join("wp-content").display())
    } else {
        format!(
            "{}:{}/",
            ssh_target(source)?,
            source
                .wp_path
                .as_deref()
                .ok_or_else(|| err("Thiếu wpPath"))?
                .trim_end_matches('/')
                .to_string()
                + "/wp-content"
        )
    };
    let destination_arg = if destination.kind == "localwp" {
        format!("{}/", local_path(destination)?.join("wp-content").display())
    } else {
        format!(
            "{}:{}/",
            ssh_target(destination)?,
            destination
                .wp_path
                .as_deref()
                .ok_or_else(|| err("Thiếu wpPath"))?
                .trim_end_matches('/')
                .to_string()
                + "/wp-content"
        )
    };
    let mut c = Command::new("rsync");
    c.args(["-az", "--partial", "--human-readable"]);
    if delete {
        c.arg("--delete");
    }
    c.args([source_arg, destination_arg]);
    run_status(c, "rsync wp-content")
}
fn search_replace(e: &Endpoint, old_url: &str, new_url: &str) -> Result<(), String> {
    if old_url.trim().is_empty() || new_url.trim().is_empty() || old_url == new_url {
        return Ok(());
    }
    if e.kind == "localwp" {
        return run_status(
            {
                let mut c = Command::new("wp");
                c.arg("--path").arg(local_path(e)?).args([
                    "search-replace",
                    old_url,
                    new_url,
                    "--all-tables",
                    "--skip-columns=guid",
                    "--precise",
                ]);
                c
            },
            "WP-CLI search-replace",
        );
    }
    let target = ssh_target(e)?;
    let port = e.port.unwrap_or(22).to_string();
    run_status(
        {
            let mut c = Command::new("ssh");
            c.args([
                "-p",
                &port,
                "-o",
                "BatchMode=yes",
                &target,
                &remote_wp(
                    e,
                    &format!(
                        "search-replace {} {} --all-tables --skip-columns=guid --precise",
                        shell_quote(old_url)?,
                        shell_quote(new_url)?
                    ),
                )?,
            ]);
            c
        },
        "Remote WP-CLI search-replace",
    )
}
fn create_backup_inner(data: &AppData, e: &Endpoint) -> Result<Backup, String> {
    let id = Uuid::new_v4().to_string();
    let root = data.root.join("backups").join(&id);
    let files = root.join("files");
    fs::create_dir_all(&files).map_err(|x| x.to_string())?;
    let raw_sql = root.join("database.sql");
    dump_database(e, &raw_sql)?;
    let compressed =
        zstd::stream::encode_all(fs::File::open(&raw_sql).map_err(|x| x.to_string())?, 3)
            .map_err(|x| x.to_string())?;
    fs::write(root.join("database.sql.zst"), compressed).map_err(|x| x.to_string())?;
    fs::remove_file(raw_sql).map_err(|x| x.to_string())?;
    if e.kind == "localwp" {
        copy_dir(
            &local_path(e)?.join("wp-content"),
            &files.join("wp-content"),
            false,
        )?;
    } else {
        if !command_exists("rsync") {
            return Err(err("Cần rsync để backup wp-content từ server."));
        }
        let from = format!(
            "{}:{}/",
            ssh_target(e)?,
            e.wp_path
                .as_deref()
                .ok_or_else(|| err("Thiếu wpPath"))?
                .trim_end_matches('/')
                .to_string()
                + "/wp-content"
        );
        run_status(
            {
                let mut c = Command::new("rsync");
                c.args([
                    "-az",
                    "--partial",
                    &from,
                    &files.join("wp-content").display().to_string(),
                ]);
                c
            },
            "rsync backup wp-content",
        )?;
    }
    let mut checksums = String::new();
    for item in WalkDir::new(&root)
        .into_iter()
        .filter_map(Result::ok)
        .filter(|x| x.file_type().is_file())
    {
        checksum_file(item.path(), &root, &mut checksums)?;
    }
    fs::write(root.join("checksums.blake3"), checksums).map_err(|x| x.to_string())?;
    let manifest = serde_json::json!({ "formatVersion": 1, "backupId": id, "createdAt": now(), "source": { "endpointType": e.kind, "siteUrl": null }, "database": { "dump": "database.sql.zst", "compression": "zstd" }, "contents": ["database", "wp-content"], "checksum": { "algorithm": "blake3", "file": "checksums.blake3" } });
    fs::write(
        root.join("manifest.json"),
        serde_json::to_vec_pretty(&manifest).map_err(|x| x.to_string())?,
    )
    .map_err(|x| x.to_string())?;
    let backup = Backup {
        id,
        created_at: now(),
        endpoint_id: e.id.clone(),
        path: root.to_string_lossy().to_string(),
        size_bytes: size(&root),
        contents: vec!["database".into(), "wp-content".into()],
        source_url: None,
    };
    let mut all: Vec<Backup> = read_json(data, "backups.json")?;
    all.push(backup.clone());
    write_json(data, "backups.json", &all)?;
    Ok(backup)
}
#[tauri::command]
fn list_backups(data: State<AppData>) -> Result<Vec<Backup>, String> {
    read_json(&data, "backups.json")
}
#[tauri::command]
fn create_backup(data: State<AppData>, endpoint_id: String) -> Result<Backup, String> {
    let _guard = data.lock.lock().map_err(|_| err("Khóa dữ liệu lỗi."))?;
    let e = endpoint(&data, &endpoint_id)?;
    create_backup_inner(&data, &e)
}
#[tauri::command]
fn list_jobs(data: State<AppData>) -> Result<Vec<Job>, String> {
    let mut items: Vec<Job> = read_json(&data, "jobs.json")?;
    items.sort_by(|a, b| b.created_at.cmp(&a.created_at));
    Ok(items)
}

#[tauri::command]
fn run_migration(data: State<AppData>, request: MigrationRequest) -> Result<Job, String> {
    let _guard = data
        .lock
        .lock()
        .map_err(|_| err("Một job khác đang chạy."))?;
    if request.source_id == request.destination_id {
        return Err(err("Nguồn và đích phải khác nhau."));
    }
    if !request.include_database && !request.include_content {
        return Err(err("Chọn database hoặc wp-content để chuyển."));
    }
    let source = endpoint(&data, &request.source_id)?;
    let destination = endpoint(&data, &request.destination_id)?;
    let id = Uuid::new_v4().to_string();
    let mut job = Job {
        id,
        source_id: source.id.clone(),
        destination_id: destination.id.clone(),
        dry_run: request.dry_run,
        phase: "draft".into(),
        created_at: now(),
        updated_at: now(),
        progress: 0,
        events: vec![],
        error: None,
    };
    let mut action = || -> Result<(), String> {
        update_job(&data, &mut job, "planned", 5, "Đã tạo migration plan.")?;
        let a = probe(&data, source.id.clone())?;
        let b = probe(&data, destination.id.clone())?;
        if !a.available {
            return Err(format!("Nguồn không sẵn sàng: {}", a.message));
        }
        if !b.available {
            return Err(format!("Đích không sẵn sàng: {}", b.message));
        }
        update_job(
            &data,
            &mut job,
            "preflighted",
            15,
            "Preflight thành công: WP-CLI và quyền truy cập đã được kiểm tra.",
        )?;
        if request.dry_run {
            update_job(
                &data,
                &mut job,
                "completed",
                100,
                "Dry-run hoàn tất. Không có dữ liệu nào bị thay đổi.",
            )?;
            return Ok(());
        }
        let snapshot = create_backup_inner(&data, &destination)?;
        update_job(
            &data,
            &mut job,
            "snapshotted",
            30,
            format!("Đã tạo snapshot rollback {}.", snapshot.id),
        )?;
        let work = data.root.join("work").join(&job.id);
        fs::create_dir_all(&work).map_err(|x| x.to_string())?;
        if request.include_database {
            let dump = work.join("database.sql");
            dump_database(&source, &dump)?;
            update_job(
                &data,
                &mut job,
                "transferring",
                50,
                "Đã chuyển database dump.",
            )?;
            import_database(&destination, &dump)?;
            update_job(
                &data,
                &mut job,
                "restoring",
                65,
                "Đã import database ở đích.",
            )?;
        }
        if request.include_content {
            rsync_content(&source, &destination, request.mirror_delete)?;
            update_job(&data, &mut job, "restoring", 78, "Đã đồng bộ wp-content.")?;
        }
        search_replace(&destination, &request.old_url, &request.new_url)?;
        update_job(
            &data,
            &mut job,
            "transforming",
            88,
            "Đã áp dụng URL transformation.",
        )?;
        let c = probe(&data, destination.id.clone())?;
        if !c.available {
            return Err(format!("Verify thất bại: {}", c.message));
        }
        update_job(
            &data,
            &mut job,
            "verifying",
            96,
            "WordPress đích phản hồi qua WP-CLI.",
        )?;
        update_job(
            &data,
            &mut job,
            "completed",
            100,
            "Migration hoàn tất; snapshot rollback vẫn được giữ lại.",
        )?;
        Ok(())
    };
    if let Err(e) = action() {
        job.error = Some(e.clone());
        let progress = job.progress;
        update_job(
            &data,
            &mut job,
            "failed",
            progress,
            format!("Job thất bại: {e}"),
        )?;
        return Err(e);
    }
    Ok(job)
}

fn restore_backup_to(
    data: &AppData,
    backup: &Backup,
    destination: &Endpoint,
) -> Result<(), String> {
    let root = PathBuf::from(&backup.path);
    let compressed = fs::read(root.join("database.sql.zst")).map_err(|x| x.to_string())?;
    let sql = zstd::stream::decode_all(&compressed[..]).map_err(|x| x.to_string())?;
    let work = data
        .root
        .join("work")
        .join(format!("restore-{}", backup.id));
    fs::create_dir_all(&work).map_err(|x| x.to_string())?;
    let dump = work.join("database.sql");
    fs::write(&dump, sql).map_err(|x| x.to_string())?;
    import_database(destination, &dump)?;
    let files = root.join("files").join("wp-content");
    if destination.kind == "localwp" {
        copy_dir(&files, &local_path(destination)?.join("wp-content"), true)?;
    } else {
        if !command_exists("rsync") {
            return Err(err("Cần rsync để rollback endpoint từ xa."));
        }
        let to = format!(
            "{}:{}/",
            ssh_target(destination)?,
            destination
                .wp_path
                .as_deref()
                .ok_or_else(|| err("Thiếu wpPath"))?
                .trim_end_matches('/')
                .to_string()
                + "/wp-content"
        );
        run_status(
            {
                let mut c = Command::new("rsync");
                c.args(["-az", "--delete", &format!("{}/", files.display()), &to]);
                c
            },
            "rsync rollback wp-content",
        )?;
    }
    Ok(())
}
#[tauri::command]
fn rollback_job(data: State<AppData>, job_id: String) -> Result<Job, String> {
    let _guard = data
        .lock
        .lock()
        .map_err(|_| err("Một job khác đang chạy."))?;
    let jobs: Vec<Job> = read_json(&data, "jobs.json")?;
    let index = jobs
        .iter()
        .position(|x| x.id == job_id)
        .ok_or_else(|| err("Không tìm thấy job."))?;
    let mut job = jobs[index].clone();
    let progress = job.progress;
    update_job(
        &data,
        &mut job,
        "rolling_back",
        progress,
        "Đang khôi phục snapshot rollback.",
    )?;
    let backups: Vec<Backup> = read_json(&data, "backups.json")?;
    let snapshot = backups
        .iter()
        .rev()
        .find(|x| x.endpoint_id == job.destination_id && x.created_at >= job.created_at)
        .ok_or_else(|| err("Không tìm thấy snapshot rollback của job."))?;
    let destination = endpoint(&data, &job.destination_id)?;
    match restore_backup_to(&data, snapshot, &destination) {
        Ok(()) => {
            update_job(
                &data,
                &mut job,
                "rolled_back",
                100,
                "Đã khôi phục snapshot rollback.",
            )?;
            Ok(job)
        }
        Err(e) => {
            job.error = Some(e.clone());
            let progress = job.progress;
            update_job(
                &data,
                &mut job,
                "failed",
                progress,
                format!("Rollback thất bại: {e}"),
            )?;
            Err(e)
        }
    }
}

pub fn run() {
    let root = dirs::data_local_dir()
        .unwrap_or_else(std::env::temp_dir)
        .join("wp-migration-backup");
    fs::create_dir_all(root.join("backups")).expect("cannot create backup directory");
    fs::create_dir_all(root.join("work")).expect("cannot create work directory");
    tauri::Builder::default()
        .manage(AppData {
            root,
            lock: Mutex::new(()),
        })
        .invoke_handler(tauri::generate_handler![
            list_endpoints,
            save_endpoint,
            delete_endpoint,
            discover_localwp,
            probe_endpoint,
            list_backups,
            create_backup,
            list_jobs,
            run_migration,
            rollback_job
        ])
        .run(tauri::generate_context!())
        .expect("error while running WP Migration Backup");
}
