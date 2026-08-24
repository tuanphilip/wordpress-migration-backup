# Kiến trúc và hợp đồng adapter

## Thành phần

```text
React UI (Sites, Backups, Wizard, Logs)
                 │ Tauri commands/events
Rust Job Engine (plan, state machine, audit log, rollback)
       ┌─────────┼──────────┬─────────────┐
 LocalWP adapter  SSH adapter  Coolify adapter
       │              │              │
  files + SQL      WP-CLI/rsync    API + SSH/Docker
```

UI chỉ tạo plan, hiển thị trạng thái và yêu cầu xác nhận; Job Engine chịu trách nhiệm thực thi và lưu trạng thái. Điều này cho phép job tiếp tục/khôi phục độc lập với từng màn hình UI.

## Endpoint thống nhất

```ts
type Endpoint =
  | { id: string; type: 'localwp'; sitePath: string; phpPath?: string }
  | { id: string; type: 'ssh'; host: string; port: number; user: string; wpPath: string }
  | { id: string; type: 'coolify'; apiUrl: string; resourceUuid: string; serverSshRef: string };
```

`serverSshRef` là khóa tham chiếu đến credential store, không phải private key hay password. Endpoint mô tả nơi và cách thao tác; adapter quyết định các câu lệnh chi tiết.

## Hợp đồng adapter đề xuất

```ts
interface EndpointAdapter {
  probe(endpoint: Endpoint): Promise<EndpointCapabilities>;
  preflight(endpoint: Endpoint, scope: MigrationScope): Promise<PreflightReport>;
  createSnapshot(endpoint: Endpoint, scope: MigrationScope): Promise<Snapshot>;
  transfer(source: Snapshot, destination: Endpoint, options: TransferOptions): AsyncIterable<JobEvent>;
  restore(snapshot: Snapshot, destination: Endpoint): AsyncIterable<JobEvent>;
  transform(destination: Endpoint, rules: TransformRules): Promise<void>;
  verify(endpoint: Endpoint, expected: VerifyExpectation): Promise<VerifyReport>;
}
```

Adapter không được tự ý xóa dữ liệu. Mọi thao tác destructive phải nằm trong plan đã được người dùng xác nhận, có snapshot rollback và được ghi audit log.

## State machine của job

```text
Draft → Planned → Preflighted → Snapshotted → Transferring
  → Restoring → Transforming → Verifying → Completed
                                  └→ Failed → RollingBack → RolledBack
```

Mỗi chuyển trạng thái phải bền vững trên đĩa. Sự kiện tiến độ gồm `jobId`, pha, bytes đã truyền/tổng bytes (nếu biết), thông điệp an toàn để hiển thị, và timestamp.

## Coolify

Coolify adapter có hai lớp:

- **Control plane:** gọi API để tìm service, cập nhật Compose khi được yêu cầu và khởi chạy/theo dõi deploy qua resource UUID.
- **Data plane:** kết nối SSH trực tiếp tới server Coolify, dùng `docker exec`, volume hoặc rsync để làm việc với WordPress. File lớn không đi qua UI hay Coolify API.

## Bảo mật vận hành

- Windows Credential Manager, macOS Keychain hoặc Linux Secret Service chứa secret.
- Log được redaction trước khi ghi hoặc xuất.
- Host key SSH cần được xác thực/lưu fingerprint; không mặc định chấp nhận host key thay đổi.
- Lệnh shell phải dùng tham số được escape và không ghép input người dùng tùy tiện.
