# Thiết kế MVP

## Mục tiêu

MVP xác thực một lời hứa cốt lõi: người dùng có thể di chuyển một WordPress từ LocalWP đến máy chủ SSH hoặc Coolify, và khôi phục khi có lỗi, mà không phải tự ghép các lệnh rsync, mysqldump và WP-CLI.

## Personas và phạm vi

| Persona | Nhu cầu chính |
| --- | --- |
| Developer WordPress | Đẩy site LocalWP lên staging/production nhanh, thay URL đúng và có dry-run. |
| Agency nhỏ | Quản lý nhiều site, lưu lịch sử job và quay lại snapshot khi deploy lỗi. |
| Admin Coolify | Provision/deploy service bằng Coolify nhưng truyền dữ liệu lớn trực tiếp tới server. |

Không hỗ trợ trong MVP: endpoint chỉ FTP, multisite, remote-to-remote trực tiếp, backup incremental, scheduler cloud và plugin bridge.

## Màn hình

| Màn hình | Nội dung và hành động chính |
| --- | --- |
| Sites | Danh sách site LocalWP đã phát hiện và endpoint đã lưu; kiểm tra kết nối. |
| Backups | Tạo backup, xem manifest, kiểm tra checksum, restore một snapshot. |
| Migration wizard | Chọn nguồn/đích → dữ liệu → URL → preview → chạy job. |
| Job detail | Tiến độ theo pha, log đã che secret, retry/resume, mở rollback snapshot. |
| Credentials | Thêm SSH key/token Coolify; chỉ lưu tham chiếu trong app, secret nằm ở OS credential store. |

## Wizard migration

1. **Nguồn và đích:** chỉ hiển thị cặp endpoint tương thích; test kết nối trước khi tiếp tục.
2. **Phạm vi:** chọn full clone hoặc database / uploads / themes / plugins. `mirror --delete` bị tắt mặc định.
3. **Biến đổi:** xác nhận URL cũ, URL mới, database prefix và tùy chọn cache flush.
4. **Preview:** dry-run hiển thị lệnh dự kiến, dung lượng, số file, bảng database, không gian trống và cảnh báo.
5. **Thực thi:** người dùng xác nhận lần cuối; với job thật, engine chụp snapshot đích trước.

## Tiêu chí hoàn thành MVP

- Có thể hoàn tất LocalWP → SSH và SSH → LocalWP với một site WordPress thông thường.
- Có thể triển khai/ghi dữ liệu vào WordPress service Coolify đã tồn tại.
- Job dừng do mất kết nối có thể resume khi transfer backend hỗ trợ.
- Lỗi sau restore có thể rollback từ snapshot được tạo trước job.
- Không có password, private key, database DSN đầy đủ hoặc token trong log/manifest.

## Backlog sau MVP

1. S3/Backblaze/SFTP/NAS và incremental content-addressed chunks.
2. Server A → Server B trực tiếp, không relay qua máy desktop.
3. Cutover WooCommerce, multisite và đồng bộ delta có maintenance window ngắn.
4. cPanel/FTP với archive + installer PHP tự xóa.
