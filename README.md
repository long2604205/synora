# Synora 0.4.0

Ứng dụng terminal native bằng Rust và Zed GPUI. Sáu theme sáng và tối, font mặc định Inter 13 và JetBrains Mono NL. Mở các tab Windows (PowerShell), WSL hoặc SSH bằng nhấp đúp, duyệt SFTP, sửa code trong editor và xem số liệu của session đang chọn.

Đọc [HUONG-DAN.txt](HUONG-DAN.txt) để biết cách cấu hình, phím tắt và giới hạn hiện tại. Dữ liệu portable nằm cạnh file thực thi trong thư mục `data`.

## Thay đổi từ 0.3

- Menu Session luôn truy cập được bằng chuột và phím mũi tên. Chỉ khóa lệnh chưa dùng được. Bỏ nút cộng, terminal và trợ giúp trên thanh dọc.
- File > Settings, Help > About Synora và Help > Keyboard Shortcuts mở ba hộp thoại riêng. App lưu lựa chọn vào data/sessions.json và đọc được cấu hình cũ.
- Sáu theme, font hệ thống, ba cỡ chữ riêng, ảnh nền với bốn cách hiển thị, chín điểm neo, độ mờ và phạm vi áp dụng.
- Ctrl++ / Ctrl+=, Ctrl+− và Ctrl+0 tác động tới vùng đang xem. Zoom editor và terminal được lưu riêng.
- Đọc file từ Windows, WSL hoặc SSH theo nội dung. Hỗ trợ văn bản nhiều mã hóa, ảnh, SVG có mã nguồn, PDF trên Windows, phát media theo codec, danh mục ZIP, trích văn bản Office, log lớn và hex. Chi tiết và giới hạn nằm trong HUONG-DAN.txt. Xem nhị phân chỉ đọc.
- Thông tin About lấy từ môi trường build và máy chạy. Mã sau số phiên bản là tiền tố SHA-256 của các file src, Cargo.toml, Cargo.lock, build.rs và tài nguyên phiên bản. Đây là mã nhận diện mã nguồn. SHA256SUMS.txt dùng để kiểm tra chính tệp EXE.

## Tính năng đã có từ 0.3

- Trình duyệt WSL và chế độ SSH không có SFTP liệt kê thư mục bằng sh, dùng ký tự NUL để phân cách tên file. Không phụ thuộc vào tùy chọn -printf của GNU find. Lệnh lưu lấy nhóm và quyền ở dạng số bằng stat để tương thích với BusyBox.
- Menu chuột phải riêng cho session, thư mục, tệp và tab. Thao tác xóa luôn có bước xác nhận. Chỉ xóa từng tệp hoặc thư mục rỗng.
- Expand All duyệt theo chiều rộng và gửi một yêu cầu mỗi lần. Hỗ trợ dừng, tiếp tục theo đợt và thu gọn. Xem HUONG-DAN.txt để biết quy tắc bỏ qua các nhánh hệ thống khi duyệt từ gốc.
- Ẩn bộ chọn session phụ trên toolbar khi không có tab.

## Build trên Windows x64

Cần Rust 1.94.0 hoặc bản tương thích, Cargo, Visual Studio Build Tools với Desktop development with C++ và Windows SDK. Có thể cài bằng rustup và Visual Studio Installer. Chạy trong Developer PowerShell for VS ở thư mục chứa Cargo.toml.

```powershell
rustup toolchain install 1.94.0-x86_64-pc-windows-msvc --profile minimal
rustup override set 1.94.0-x86_64-pc-windows-msvc
cargo test --locked
cargo build --locked --release --target x86_64-pc-windows-msvc
```

Chạy `target\x86_64-pc-windows-msvc\release\synora.exe`. Dùng `build-windows.cmd` để tự chạy test, build và tạo file ZIP trong `dist`. Script CMD có thể chạy trực tiếp từ Explorer mà không phải chạy file .ps1. Workflow trong `.github/workflows/windows.yml` cũng thực hiện quy trình này khi kích hoạt thủ công. Chưa chạy workflow từ môi trường đóng gói.

Cargo.lock cố định phiên bản thư viện. Lần build đầu cần mạng để Cargo tải các dependency ngoài vendor. Các font và icon đã có sẵn. Không cần tải runtime riêng cho bản portable.

## Build chéo đã sử dụng

Môi trường Linux x86-64, Rust 1.94.0, MinGW-w64 GCC 14 POSIX và windres. Cần lệnh x86_64-w64-mingw32-gcc, g++, ar và windres trên PATH. Máy build Linux dùng thư viện phát triển X11, xkbcommon, Wayland, Fontconfig và trình điều khiển Vulkan cho phần chạy thử native.

```bash
rustup target add x86_64-pc-windows-gnu
cargo build --locked --release --target x86_64-pc-windows-gnu
cargo test --locked
```

File tạo ra ở `target/x86_64-pc-windows-gnu/release/synora.exe`. Thư mục phát hành chứa file này đổi tên thành Synora.exe, hướng dẫn, thông báo bản quyền và checksum. App dùng Direct3D trên Windows. Các shader HLSL được nhúng trong chương trình và biên dịch khi khởi động bằng D3DCompiler của Windows.

## Đọc mã nguồn

| File | Chức năng |
| --- | --- |
| src/main.rs | Khởi động GPUI, kích thước cửa sổ và log lỗi |
| src/art.rs | Font nhúng, SVG và bảng màu |
| src/desk.rs | Session, trạng thái tab, phím tắt, lưu và xác nhận |
| src/appearance.rs | Sáu bảng màu và cấu hình được lưu |
| src/settings.rs | Bản nháp Settings, About, ảnh nền, chọn font và xem trước |
| src/preview.rs | Nhận diện nội dung, giải mã ảnh, văn bản, ZIP, Office, PDF |
| src/viewer.rs | Chuyển chế độ xem, zoom, hiển thị các dòng theo vùng cuộn |
| src/media.rs | Trình phát Windows tùy chọn qua MCIWnd |
| src/ui.rs | Thanh công cụ, cây tệp ảo hóa, editor, terminal và footer |
| src/context_menu.rs | Menu đúng với session, tệp, thư mục hoặc tab được nhấp phải |
| src/tree.rs | Hàng đợi duyệt cây theo từng đợt |
| src/backend.rs | ConPTY, SSH russh, xác thực, kiểm tra host key, WSL và quản lý tiến trình |
| src/files.rs | SFTP, tệp cục bộ, WSL, hash và ghi thay thế |
| src/terminal.rs | Phân tích VT100, vẽ text bằng GPUI, phím và chọn văn bản |
| src/metrics.rs | sysinfo trên máy cục bộ và snapshot Linux cho SSH hoặc WSL |
| build.rs | Nhúng icon, phiên bản và manifest Windows |

## Kiểm thử

Bộ test chuẩn chạy bằng `cargo test --locked`. Các test chỉ áp dụng Linux được đánh dấu theo nền tảng. Test tích hợp `backend::integration::loopback` tách riêng vì cần máy SSH thử nghiệm cô lập.

Để chạy lại test tích hợp trên Linux, dùng một máy chủ thử nghiệm chỉ lắng nghe 127.0.0.1 cổng 22347. Tài khoản thử nghiệm dev dùng mật khẩu temporary và cho phép khóa Ed25519 riêng của fixture. Đặt SYNORA_TEST_DIR trỏ tới thư mục home riêng của fixture dùng chung với tiến trình test, chứa private key thử nghiệm .testkey. Máy chủ cần cho phép PTY, exec và SFTP. Chạy `cargo test --locked loopback -- --ignored`. Test tạo các file check theo PID trong thư mục đó. Không dùng tài khoản, khóa hoặc máy chủ thật cho test này. ZIP không chứa khóa hay cấu hình đăng nhập cá nhân.

Đã chạy 31 test chuẩn trên Linux cùng test tích hợp SSH riêng bằng mật khẩu và khóa. Đã kiểm tra GPUI bằng X11 và Vulkan phần mềm. Các thao tác thử gồm lưu cấu hình SSH, nhấp đơn, nhấp đúp, dùng lại tab, đóng tab cuối, chuyển kích thước, mở tệp SFTP trong editor, lưu bằng Ctrl+S và kiểm tra nội dung đích. Kiểm thử tích hợp bao gồm đổi tên và xóa tệp SFTP tạm thời. Bộ test tệp cũng đã chạy với sh và các applet BusyBox 1.36.1. Trong thử nghiệm giao diện, một chương trình mô phỏng wsl.exe trả về danh sách distro UTF-16LE và thực thi lệnh trên BusyBox của Linux. Các file mô phỏng không được đóng gói. Chưa chạy thử PowerShell, WSL, Direct3D và thao tác cửa sổ trên Windows thật.

Riêng 0.4 đã thử chọn và lưu sáu theme, chọn font, chỉnh cỡ chữ, hủy và áp dụng, chọn và xóa ảnh, zoom terminal và editor, chuyển SVG giữa mã nguồn và ảnh, đọc nhị phân, ZIP, DOCX và log lớn. Ca BusyBox sửa UTF-16LE có BOM và CRLF rồi so sánh byte. Bài thử GUI SSH dùng SFTP để mở ảnh, nhị phân và lưu file. Test riêng cho Windows đã biên dịch chéo bằng --no-run. Các API Windows.Data.Pdf, MCIWnd, chọn đường dẫn Windows, ứng dụng mặc định, Direct3D và ConPTY cần kiểm tra trên Windows thật.

### Chạy lại test BusyBox trên Linux

Trong một thư mục tạm mới, đặt chương trình busybox và liên kết các tên sh, cat, stat, id, mktemp, sha256sum, cut, chgrp, chmod, mv và rm tới nó. Đưa thư mục này lên đầu PATH rồi chạy cargo test --locked files::. Test tạo dữ liệu trong thư mục tạm của máy và kiểm tra tên tệp đặc biệt, vòng liên kết, đổi tên, lưu an toàn và phát hiện xung đột.

### Kiểm thử cửa sổ Windows

`tests/windows_frame.rs` là bài kiểm tra dành cho desktop Windows có Direct3D. Test khởi động riêng một tiến trình Synora, tìm cửa sổ theo PID, gửi WM_NCHITTEST tới vùng kéo và tám vùng đổi kích thước, gửi sự kiện chuột tới các nút caption rồi kiểm tra trạng thái Win32. Test tách khỏi bộ test mặc định để có thể build trên máy CI không có desktop.

```powershell
cargo test --locked --release --test windows_frame -- --ignored --nocapture
```

Để kiểm tra thủ công, kéo thanh trống cạnh Help, nhấp đúp để phóng to và khôi phục, kéo các cạnh và góc ở mức scale 100%, 125% và 150%, thu nhỏ rồi khôi phục từ taskbar. Chỉnh một tệp trước khi bấm X và kiểm tra hộp thoại xác nhận bỏ thay đổi.

### Giao diện

Các tham số màu và hình dáng menu tham khảo [Islands Dark](https://github.com/JetBrains/intellij-community/blob/master/platform/platform-resources/src/themes/islands/ManyIslandsDark.theme.json). Menu, hộp thoại và các icon được dựng trong Rust/GPUI. Ba nút cửa sổ nằm bên phải như ảnh tham chiếu. Các biến kích thước menu và vùng kéo nằm trong `vendor/gpui/src/synora_frame.rs`, dùng chung cho layout và Win32.

## Các thư viện được điều chỉnh

- vendor/gpui dựa trên Zed GPUI 0.2.2. Đã điều chỉnh build.rs và directx_renderer.rs để biên dịch HLSL nhúng từ bộ nhớ và dùng manifest do app cung cấp. Bản 0.2 bổ sung synora_frame.rs, điều chỉnh gpui.rs, platform/windows/events.rs và platform/windows/window.rs để chuyển kéo, resize, nhấp đúp về Win32 và bật phóng to/khôi phục.
- vendor/vt100 dựa trên 0.16.2. Đã sửa grid.rs để giữ prompt và đưa dòng bị đẩy ra khỏi khung vào scrollback khi thu nhỏ terminal.
- vendor/xattr dựa trên 0.2.3. Đã cập nhật hằng lỗi cho Linux và Android vì libc mới dùng ENODATA.

Các file license đi kèm trong vendor, assets và notices. Cargo có thể cảnh báo về khả năng tương thích với Rust tương lai của dependency num-bigint-dig 0.8.4. Bản build này dùng Rust 1.94.0.
