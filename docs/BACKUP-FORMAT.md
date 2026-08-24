# Định dạng backup

Backup có định dạng mở, độc lập với `.wpress` hoặc package của một plugin. Mỗi backup là một thư mục/ archive logic như sau:

```text
site-backup/
├── manifest.json
├── database.sql.zst
├── files/
│   ├── wp-content/
│   └── wp-config-template.php
├── checksums.blake3
└── metadata/
    ├── wordpress.json
    ├── plugins.json
    └── migration-plan.json
```

## `manifest.json`

Schema tối thiểu:

```json
{
  "formatVersion": 1,
  "backupId": "uuid",
  "createdAt": "2026-08-25T10:00:00Z",
  "source": { "endpointType": "localwp", "siteUrl": "https://example.test" },
  "database": { "prefix": "wp_", "dump": "database.sql.zst", "compression": "zstd" },
  "wordpress": { "version": "6.x", "phpVersion": "8.x", "databaseVersion": "8.x" },
  "contents": ["database", "wp-content"],
  "checksum": { "algorithm": "blake3", "file": "checksums.blake3" }
}
```

Manifest không chứa database password, SSH credential, token Coolify hoặc private key. URL là metadata chức năng, không phải secret.

## Tính toàn vẹn và mã hóa

- `checksums.blake3` chứa digest BLAKE3 của mọi payload để kiểm tra trước restore.
- Database nén bằng zstd; ưu tiên tốc độ hơn tỷ lệ nén tối đa.
- Khi backup ra kho từ xa, payload có thể được mã hóa bằng age hoặc AES-256. Metadata cần chỉ rõ thuật toán và key reference, tuyệt đối không chứa key.
- Restore dừng ngay khi manifest sai phiên bản hỗ trợ hoặc checksum không khớp, trừ khi người dùng thực hiện thao tác phục hồi có xác nhận rõ ràng.

## Snapshot rollback

Trước restore/mirror thực, engine tạo snapshot đích với cùng format. Snapshot được liên kết với `jobId` và chỉ được dọn theo chính sách retention sau khi job đã thành công và người dùng có cơ hội kiểm tra.
