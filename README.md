# WordPress Migration Backup

Ứng dụng desktop mã nguồn mở giúp sao lưu, di chuyển và đồng bộ WordPress an toàn giữa LocalWP, máy chủ SSH và Coolify. Dự án ưu tiên tốc độ truyền trực tiếp qua SSH, backup có phiên bản, khả năng khôi phục và trải nghiệm GUI rõ ràng.

## Vấn đề giải quyết

Các công cụ hiện có thường chỉ giải một phần bài toán: plugin dễ dùng nhưng không tối ưu cho dữ liệu lớn; script SSH nhanh nhưng thiếu GUI và quản lý job; công cụ backup tổng quát không hiểu database hay URL WordPress. Dự án kết hợp các ưu điểm này trong một luồng thống nhất:

`Plan → Preflight → Snapshot → Transfer → Restore → Transform → Verify → Commit / Rollback`

Mọi địa điểm chứa WordPress được biểu diễn là một **endpoint**, vì vậy người dùng chỉ cần chọn nguồn, đích và phạm vi dữ liệu cần chuyển.

## MVP

Phiên bản đầu tiên tập trung vào các tình huống có giá trị cao nhất:

- Tự phát hiện website LocalWP.
- Kết nối endpoint SSH và endpoint Coolify đã tồn tại.
- Sao lưu đầy đủ: database, `wp-content`, manifest và checksum.
- Di chuyển hai chiều LocalWP ↔ SSH/Coolify.
- Dry-run, theo dõi tiến độ, log có thể xuất và snapshot rollback.
- Thay URL bằng WP-CLI.
- Chế độ an toàn: không xóa file ở đích trừ khi người dùng bật rõ ràng.

FTP/cPanel, cloud backup, multisite, incremental backup và WooCommerce cutover nâng cao thuộc các giai đoạn sau MVP.

## Công nghệ định hướng

- **Desktop:** Tauri 2, React và TypeScript.
- **Job engine:** Rust, tách biệt UI để chạy job bền vững, kiểm tra checksum và resume.
- **Truyền dữ liệu:** SSH + rsync ưu tiên; archive theo chunk là phương án dự phòng.
- **WordPress:** WP-CLI cho kiểm tra, dump/import database và search-replace.
- **Backup:** zstd để nén, BLAKE3 để kiểm tra toàn vẹn; mã hóa age hoặc AES-256 khi đưa lên kho lưu trữ từ xa.

## Tài liệu

- [Thiết kế MVP](docs/MVP-DESIGN.md)
- [Kiến trúc và hợp đồng adapter](docs/ARCHITECTURE.md)
- [Định dạng backup](docs/BACKUP-FORMAT.md)
- [Luồng migration](docs/MIGRATION-FLOWS.md)

## Nguyên tắc an toàn

- Dry-run là mặc định cho migration mới.
- Luôn tạo snapshot ở đích trước khi ghi đè.
- Secret chỉ được lưu ở keychain/credential store của hệ điều hành, không nằm trong JSON hoặc log.
- Xác nhận URL/domain trước cutover.
- Không sao chép trực tiếp data directory của MySQL/MariaDB; database luôn được export/import dưới dạng SQL.

## Trạng thái

MVP đã có mã nguồn desktop, gồm UI React/Tauri, lưu endpoint/job trên máy, LocalWP discovery, tạo backup `manifest + database.sql.zst + wp-content + BLAKE3`, migration LocalWP/SSH/Coolify, dry-run và rollback snapshot.

## Chạy ứng dụng

Điều kiện: Node.js 22+, Rust stable, Visual Studio C++ Build Tools và Windows SDK (trên Windows), cùng các công cụ cần cho endpoint tương ứng: `wp`, `ssh` và `rsync` (khi đồng bộ file từ xa). Trên Windows, chạy lệnh trong **x64 Native Tools Command Prompt for VS 2022** để linker có đủ SDK libraries.

```powershell
npm install
npm run tauri dev
```

Build bản phân phối:

```powershell
npm run tauri build
```

Dữ liệu ứng dụng (endpoint, audit log, backup và work files) được lưu dưới thư mục dữ liệu cục bộ của hệ điều hành trong `wp-migration-backup`; không được commit vào repository.
