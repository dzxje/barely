<h1 align="center">Smooth – bản tiếng Việt của dzxje</h1>
<p align="center">Thanh tác vụ, menu Start, Alt+Tab và cài đặt nhanh cho Windows 11, gom lại thành những viên nang kính.</p>

![Bảng chính, cài đặt nhanh, bảng hệ thống và thanh viên nang](docs/images/vi/tong-quan.png)

> [!IMPORTANT]
> Đây là **bản sửa đổi cá nhân** của [fursonek/smooth](https://github.com/fursonek/smooth), dựa trên phiên bản 0.5.0.
> Đây không phải bản chính thức, và tác giả gốc không chịu trách nhiệm về những gì được sửa ở đây.
> Muốn dùng bản gốc, hãy tải ở [kho của tác giả](https://github.com/fursonek/smooth/releases/latest). Xem thêm [Nguồn và ghi công](#nguồn-và-ghi-công).

- [Có gì khác bản gốc](#có-gì-khác-bản-gốc)
- [Cài và chạy](#cài-và-chạy)
- [Phím tắt](#phím-tắt)
- [Kết nối lịch và giới hạn AI](#kết-nối-lịch-và-giới-hạn-ai)
- [Riêng tư](#riêng-tư)
- [Hạn chế đã biết](#hạn-chế-đã-biết)
- [Mã nguồn](#mã-nguồn)
- [Nguồn và ghi công](#nguồn-và-ghi-công)
- [Giấy phép](#giấy-phép)

## Có gì khác bản gốc

Phần nền là của bản gốc: thanh viên nang, menu Start, Alt+Tab có hình cửa sổ thật, cài đặt nhanh, kho tạm, trình phát nhạc, lịch
iCal, giới hạn AI của Claude Code, Codex và T3 Code, hiệu ứng kính và chuyển động. Bản này sửa và thêm:

| | |
|---|---|
| **Tiếng Việt** | Toàn bộ giao diện, cạnh tiếng Anh và tiếng Ba Lan có sẵn |
| **Viên nang** | Nhỏ gọn hơn; chỉnh được chiều cao, khoảng cách và độ bo góc; bộ xử lý, bộ nhớ và ổ đĩa gộp chung một viên và một bảng |
| **Tìm kiếm** | Ô tìm kiếm gọn hơn sau khi bấm phím Windows |
| **Lịch** | Đọc thêm cơ sở dữ liệu Notion, và nhắc trước sự kiện |
| **Truyền màn hình** | Bảng riêng để tìm và nối màn hình không dây |
| **Bluetooth** | Nối lại và ghép đôi thiết bị ngay trong bảng |
| **Micro** | Tắt mọi micro bằng một nút, và biết ứng dụng nào đang thu |
| **Giữ thức** | Không cho máy ngủ trong 30 phút, 1 giờ, 2 giờ hoặc đến khi tự tắt |
| **Ánh sáng đêm, trợ năng, nguồn** | Chỉnh trong bảng riêng, không phải mở Cài đặt Windows |
| **Phím tắt** | Gán phím riêng cho 25 chức năng |
| **Claude Code và Antigravity** | Số liệu tự cập nhật bằng cách hỏi thẳng Claude Code, thêm giới hạn của Antigravity; báo khi một phiên Claude Code đang chờ bạn hoặc đã xong |
| **Cửa sổ Cài đặt** | Kéo đi, thu nhỏ, và vẫn mở khi bạn bấm sang chỗ khác |
| **Khác** | Alt+Tab mượt hơn, thẻ ảnh trong danh sách đã sao chép, logo mới, không tự tìm bản cập nhật |

![Cài đặt viên nang và phím tắt](docs/images/vi/cai-dat.png)

## Cài và chạy

Cần **Windows 11, 64-bit (x64)**. Kho này không có sẵn file chạy, bạn tự dựng từ mã nguồn:

1. Cài [Rust](https://rustup.rs) và bộ công cụ C++ của Visual Studio (*Desktop development with C++*).
2. Dựng chương trình:

   ```powershell
   cargo build --release
   ```

3. Chạy thử cạnh thanh tác vụ của Windows. Cách này chỉ lấy phím Windows, không ẩn gì cả:

   ```powershell
   .\target\release\smooth.exe --try
   ```

| Lệnh | Tác dụng |
|---|---|
| `smooth.exe` | Chạy thật, thay thanh tác vụ của Windows |
| `smooth.exe --try` | Chạy thử bên cạnh thanh tác vụ |
| `smooth.exe --quit` | Thoát |
| `smooth.exe --restore` | Đưa thanh tác vụ của Windows trở lại |
| `smooth.exe --install` | Chép vào máy và tạo lối tắt |
| `smooth.exe --uninstall` | Gỡ bản đã cài |

Khi Smooth thoát hoặc bị lỗi, một tiến trình nhỏ chạy kèm sẽ trả lại thanh tác vụ của Windows. Nếu vẫn không thấy, hãy chạy
`smooth.exe --restore`.

Cài đặt và dữ liệu nằm trong `%LOCALAPPDATA%\Smooth`. File `config.toml` ở đó sửa tay được.

## Phím tắt

| Phím | Tác dụng |
|---|---|
| <kbd>Win</kbd>, <kbd>Win</kbd>+<kbd>S</kbd>, <kbd>Win</kbd>+<kbd>Q</kbd> | Start và tìm kiếm |
| <kbd>Win</kbd>+<kbd>1</kbd>…<kbd>9</kbd> | Mở ứng dụng thứ mấy trên thanh; thêm <kbd>Shift</kbd> để mở cửa sổ mới |
| <kbd>Win</kbd>+<kbd>A</kbd> | Cài đặt nhanh |
| <kbd>Win</kbd>+<kbd>B</kbd> | Các ứng dụng chạy nền |
| <kbd>Win</kbd>+<kbd>V</kbd> | Những gì đã sao chép |
| <kbd>Alt</kbd>+<kbd>Tab</kbd> | Chuyển cửa sổ; gõ chữ để lọc |

Có thể trả từng nhóm phím này về cho Windows, hoặc gán phím của riêng bạn, trong **Cài đặt → Phím tắt**. Khi gán, giữ Ctrl, Alt,
Shift hoặc Windows cùng một phím khác. Những tổ hợp ứng dụng nào cũng cần, như <kbd>Ctrl</kbd>+<kbd>C</kbd>, sẽ bị từ chối.

## Kết nối lịch và giới hạn AI

**Lịch** (Cài đặt → Lịch): dán địa chỉ iCal của lịch (với Google Calendar là *địa chỉ bí mật ở định dạng iCal*), hoặc nhập
mã kết nối của Notion.

**Giới hạn AI** (Cài đặt → Giới hạn AI): Smooth hỏi chương trình `claude` và `agy` trên máy, và đọc số liệu mà Codex và T3 Code để
lại. Bạn cũng có thể đưa vào một file JSON hoặc địa chỉ `https://` của riêng mình:

```json
{
  "name": "Ngân sách",
  "windows": [{ "label": "Token", "used": 40, "of": 200, "resets_at": "2027-02-01", "minutes": 43200 }]
}
```

`used` là phần trăm nếu không có `of`. `resets_at` là ngày hoặc giây Unix, `minutes` là độ dài của giới hạn; hai mục này bỏ trống được.

## Riêng tư

Smooth không có tài khoản và không gửi thống kê sử dụng. Những phần dùng mạng:

| Phần | Gửi gì, tới đâu |
|---|---|
| Thời tiết | Tên nơi bạn tìm và tọa độ của nó, tới Open-Meteo |
| Hoạt động GitHub | Tên người dùng bạn nhập, tới GitHub |
| Lịch | Yêu cầu tới địa chỉ iCal bạn thêm |
| Notion | Mã kết nối của bạn, tới Notion; trên máy, mã này được mã hóa |
| Giới hạn AI | `claude` và `agy` tự hỏi Anthropic và Google bằng đăng nhập của chúng. Smooth không đọc mã đăng nhập đó. **Phần này bật sẵn** nếu máy có hai chương trình trên; tắt trong Cài đặt → Giới hạn AI |
| Nguồn giới hạn riêng | Yêu cầu tới địa chỉ `https://` bạn thêm |

Để biết khi nào bạn chạm giới hạn, Smooth còn đọc phần cuối nhật ký phiên của Claude Code và Codex ngay trên máy, không gửi đi đâu.
Danh sách đã sao chép, việc cần làm và lịch sử dùng máy chỉ nằm trên máy bạn.

## Hạn chế đã biết

- Mới chạy trên một bản Windows, số 26300.
- Chưa thử: màn hình cảm ứng, bộ gõ kiểu IME, máy ARM64, và game toàn màn hình độc quyền (kể cả phím tắt trong game).
- Khi một chương trình chạy bằng quyền quản trị đang ở phía trước, phím Windows và Alt+Tab do Windows xử lý như thường.
- Ánh sáng đêm và truyền màn hình dùng những phần Windows không công bố đầy đủ, nên có thể hỏng sau một bản cập nhật Windows.
- Cách hỏi giới hạn của Claude Code không có trong tài liệu chính thức của nó, nên cũng có thể ngừng hoạt động.
- Màn hình ảo và Win+Tab vẫn là của Windows.

## Mã nguồn

| Thư mục | Nội dung |
|---|---|
| [`crates/motion`](crates/motion) | Chuyển động kiểu lò xo |
| [`crates/shapes`](crates/shapes) | Màu sắc, hình chữ nhật |
| [`crates/compose`](crates/compose) | Kính, bóng đổ, chữ, vẽ bằng bộ dựng hình của Windows |
| [`crates/core`](crates/core) | Phần logic không gọi tới Windows, có kiểm thử |
| [`crates/platform`](crates/platform) | Âm thanh, cửa sổ, mạng, thông báo, thanh tác vụ |
| [`crates/shell`](crates/shell) | Chương trình chính và giao diện |

Bản dịch tiếng Việt nằm ở [`crates/core/src/vi.txt`](crates/core/src/vi.txt). [docs/DESIGN.md](docs/DESIGN.md) và
[CONTRIBUTING.md](CONTRIBUTING.md) là tài liệu tiếng Anh của bản gốc, có bổ sung cho bản này.

## Nguồn và ghi công

**Smooth** do **[fursonek](https://github.com/fursonek)** tạo ra và phát triển cùng những người đóng góp. Ý tưởng, thiết kế và phần lớn
mã nguồn ở đây là của họ. Nếu bạn thích Smooth, hãy gắn sao và ủng hộ [kho gốc](https://github.com/fursonek/smooth).

| | |
|---|---|
| Dự án gốc | <https://github.com/fursonek/smooth> |
| Dựa trên | Phiên bản 0.5.0, commit [`54532c4`](https://github.com/fursonek/smooth/commit/54532c464760170e32c128003fa35e560bff170e) (25/12/2026) |
| Giấy phép gốc | GNU GPL phiên bản 3 |
| Người sửa đổi | [dzxje](https://github.com/dzxje), từ ngày 26/12/2026 |
| Những gì đã sửa | [Có gì khác bản gốc](#có-gì-khác-bản-gốc); chi tiết từng dòng nằm trong lịch sử git |

Lịch sử git của bản gốc được giữ nguyên, nên tên tác giả của từng thay đổi vẫn còn đó. Những người đã góp mã cho bản gốc tính đến
commit trên, theo tên trong git:

> fursonek, Aaditya Singh, Abirbhav Rajkhowa, Arda Karataş, Daksh Rawat, desmonub, dlndaii, electr0, Jnyananjan Sarkar, juminai,
> MihCWats, nevzery, Omar A., Sakazux, Samuel M, SIVASAI, Swetank Pritam, tilltus, ulquiorra., uqruu8, Vinayak Raj, VitorAf0nso,
> W4L0KI, yanexx01, Yash Rawalkar, Yogesh, \_0xCAFEBABE\_, 紗Y

Danh sách mới nhất: [Contributors](https://github.com/fursonek/smooth/graphs/contributors).

**Thư viện:** [windows-rs](https://github.com/microsoft/windows-rs), [serde](https://github.com/serde-rs/serde),
[serde_json](https://github.com/serde-rs/json), [toml](https://github.com/toml-rs/toml) và
[winresource](https://github.com/BenjaminRi/winresource), đều có giấy phép MIT, phần lớn kèm lựa chọn Apache 2.0.

**Dữ liệu:** thời tiết từ [Open-Meteo](https://open-meteo.com), giấy phép [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/).

**Công cụ:** phần sửa đổi được viết cùng Claude Code (Anthropic) và Antigravity (Google).

## Giấy phép

Chương trình này là phần mềm tự do theo [GNU GPL phiên bản 3](LICENSE), giống bản gốc, và không có bảo hành. Bạn được dùng, sửa và chia
sẻ lại. Nếu chia sẻ, bạn cần kèm mã nguồn, giữ ghi công, ghi rõ mình đã sửa gì và giữ nguyên giấy phép này.

Riêng `motion`, `shapes` và `compose` được tác giả gốc cho dùng theo giấy phép MIT hoặc Apache 2.0, tùy bạn chọn; bản quyền nằm trong từng
thư mục.

Smooth không liên quan tới Microsoft và không được Microsoft bảo trợ. Windows là nhãn hiệu của Microsoft.
