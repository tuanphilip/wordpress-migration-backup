# Năm luồng migration ưu tiên

## Quy ước chung

Mọi luồng đều bắt đầu bằng probe và dry-run. Khi chạy thật, snapshot đích được tạo trước bước ghi đè. Database luôn dump/import bằng SQL; không copy raw data directory của MySQL/MariaDB.

## 1. LocalWP → SSH

1. Dò `app/public`, URL và thông tin database của LocalWP.
2. Kiểm tra SSH, WP-CLI, quyền ghi, dung lượng trống và WordPress ở đích.
3. Dump SQL, tạo manifest/checksum; rsync `wp-content` theo scope đã chọn.
4. Snapshot đích, import SQL, sync file.
5. Chạy `wp search-replace`, cập nhật cấu hình cần thiết, flush cache và health check HTTP.

## 2. SSH → LocalWP

1. Kiểm tra remote WordPress qua SSH/WP-CLI và site LocalWP đích.
2. Snapshot LocalWP, dump SQL remote và rsync dữ liệu về máy.
3. Import vào database LocalWP; thay URL production thành URL local.
4. Xác minh `home`, `siteurl`, checksum và mở URL local để người dùng kiểm tra.

## 3. LocalWP → Coolify service hiện có

1. Control plane xác định resource UUID và tình trạng service.
2. Data plane SSH vào server Coolify, xác định container/volume WordPress và WP-CLI khả dụng.
3. Tạo snapshot đích, chuyển SQL/files trực tiếp tới server bằng rsync.
4. Restore trong container hoặc volume, thay URL và deploy/restart service nếu cần.
5. Theo dõi deploy, health check URL đích và rollback snapshot nếu verify thất bại.

## 4. Restore backup → endpoint tương thích

1. Đọc manifest, kiểm tra `formatVersion`, giải mã (nếu có) và xác thực BLAKE3.
2. Preflight endpoint đích và hiển thị khác biệt URL/PHP/database version.
3. Tạo snapshot đích; restore files và SQL theo phạm vi manifest.
4. Áp dụng transform URL, kiểm tra WordPress và ghi kết quả vào lịch sử backup.

## 5. Sync nhanh giữa LocalWP và SSH/Coolify

1. Người dùng chọn database, uploads, plugins, themes hoặc delta files.
2. Dry-run rsync hiển thị danh sách/thống kê thay đổi; `--delete` chỉ dùng khi bật Safe mode override.
3. Snapshot phần bị ảnh hưởng ở đích; chuyển dữ liệu và import DB nếu được chọn.
4. Chạy transform/verify phù hợp và đánh dấu job có thể rollback.

## Xử lý lỗi

- **Mất mạng khi transfer:** ghi checkpoint; resume với rsync/archive backend khi khả dụng.
- **Import hoặc verify lỗi:** không commit; tự động rollback nếu bước restore đã ghi dữ liệu và snapshot còn hợp lệ.
- **Rollback lỗi:** dừng job ở trạng thái cần can thiệp, giữ log, snapshot và hướng dẫn lệnh khôi phục an toàn.
- **URL không khớp:** chặn cutover, yêu cầu xác nhận URL nguồn/đích thay vì tự đoán.
