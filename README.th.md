# mouse-debounce

[English](README.md)

ตัวกรองคลิกเบิ้ลของเมาส์บน Windows อยู่ใน system tray เลือกปุ่มและตั้งค่า ms แยกกันได้ทีละปุ่ม

## ใช้งาน

1. โหลด `mouse_debounce.exe` จาก [release ล่าสุด](https://github.com/vimutti77/mouse-debounce/releases/latest) แล้วเปิดได้เลย ไม่ต้องติดตั้ง
2. คลิกไอคอนรูปเมาส์ใน system tray แล้วเลือกปุ่มกับค่า ms ค่าเริ่มต้นคือ Back กับ Forward ที่ 80 ms
3. ตัวเลข `blocked` ในเมนูคือจำนวนคลิกเบิ้ลที่กรองทิ้งไปแล้วตั้งแต่เปิดโปรแกรม
4. ถ้าอยากให้เปิดพร้อมเครื่อง ให้ติ๊ก **Start with Windows** (จำ path ของ .exe ไว้ ถ้าย้ายไฟล์ต้องติ๊กใหม่)

ถ้าดับเบิลคลิกที่ตั้งใจกดโดนกรองไปด้วย ให้ลดค่า ms ถ้ายังมีคลิกเบิ้ลหลุดมา ให้เพิ่มค่า ms

ค่าที่ตั้งไว้อยู่ใน `%APPDATA%\mouse_debounce\settings.txt` ถ้าอยากได้ค่าที่เมนูไม่มี (1-500) ให้แก้ไฟล์นี้แล้วเปิดโปรแกรมใหม่

ใช้ได้กับ Windows 10 เวอร์ชัน 1703 ขึ้นไป แบบ 64-bit

### คำเตือนจาก Windows SmartScreen

ไฟล์ .exe ไม่ได้เซ็นรับรอง ตอนเปิดครั้งแรก Windows อาจขึ้นว่า "Windows protected your PC" ให้กด **More info** แล้วกด **Run anyway** หรือจะ build เองจากโค้ดก็ได้

## Build

ต้องมี [Rust](https://rustup.rs) อย่างเดียว ไม่ใช้ library อื่น

    cargo test
    cargo build --release

ไฟล์ที่ได้อยู่ที่ `target\release\mouse_debounce.exe`

## ข้อจำกัด

- หน้าต่างที่รันแบบ admin จะไม่โดนกรอง ถ้าโปรแกรมนี้ไม่ได้รันแบบ admin ด้วย
- ถ้าใช้ปุ่มแบบกดค้าง แล้วสวิตช์เด้งตอนเริ่มกด โปรแกรมปลายทางจะเห็นเป็นคลิกสั้นๆ แทนการกดค้าง

## License

Copyright 2026 vimutti77 ใช้สัญญาอนุญาต [Apache License 2.0](LICENSE)
