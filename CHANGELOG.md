# Changelog

Each version starts with a short summary, followed by a list of changes, written in every interface language: Vietnamese, English, Simplified Chinese, Japanese, Russian, Korean, Spanish, French and German. Gonavo shows the section that matches its interface language in Settings > Updates, and the release workflow publishes the same section on GitHub Releases.

## v0.2.56

### Tiếng Việt

Gonavo nay có thể tìm tệp trên USB, thẻ nhớ và ổ gắn ngoài định dạng NTFS, exFAT, FAT32 hoặc FAT.

- Khi Windows gán ký tự cho ổ, Gonavo tự quét ở chế độ nền. Trong lúc chờ, bạn vẫn có thể tìm tệp trên ổ trong máy. Khi rút ổ, Gonavo giải phóng bộ nhớ dùng cho chỉ mục của ổ đó.
- Trình khởi chạy nhận phím tắt sớm hơn khi đăng nhập. Khi khởi động lại, dịch vụ dùng lại chỉ mục đã lưu của ổ NTFS trong máy nếu còn hợp lệ.
- Danh sách ổ trong Cài đặt > Tìm kiếm tự cập nhật khi cắm hoặc rút ổ. Trang này cũng cuộn mượt hơn khi đổi chiều con lăn.

### English

Gonavo can now find files on USB drives, memory cards and external disks formatted as NTFS, exFAT, FAT32 or FAT.

- Once Windows assigns a drive letter, Gonavo scans the drive in the background. You can search internal drives while the scan runs. Unplugging the drive frees the memory used by its index.
- The launcher responds to the shortcut sooner after sign-in. When the service restarts, it reuses valid saved indexes for internal NTFS drives.
- Settings > Search updates the drive list as you connect or disconnect drives. Scrolling is smoother when you reverse the mouse wheel.

### 简体中文

Gonavo 现在可以搜索采用 NTFS、exFAT、FAT32 或 FAT 格式的 U 盘、存储卡和外置硬盘上的文件。

- Windows 分配盘符后，Gonavo 会自动在后台扫描该驱动器。扫描期间仍可搜索内置硬盘。拔出驱动器后，Gonavo 会释放其索引占用的内存。
- 登录后，启动器能更早响应快捷键。服务重启时会复用内置 NTFS 驱动器上次保存的有效索引。
- 连接或移除驱动器时，“设置 > 搜索”中的驱动器列表会自动更新。反向滚动鼠标滚轮时，页面滚动更加流畅。

### 日本語

NTFS、exFAT、FAT32、FAT 形式の USB メモリ、メモリーカード、外付けドライブのファイルを検索できるようになりました。

- Windows がドライブ文字を割り当てると、Gonavo がバックグラウンドでスキャンを開始します。スキャン中も内蔵ドライブを検索できます。ドライブを取り外すと、インデックス用のメモリを解放します。
- サインイン後、より早くショートカットキーを使えるようになりました。サービスの再起動時には、内蔵 NTFS ドライブの保存済みインデックスが有効であれば再利用します。
- ドライブを接続したり取り外したりすると、「設定 > 検索」のドライブ一覧が自動で更新されます。マウスホイールの回転方向を変えたときのスクロールも滑らかになりました。

### Русский

Теперь Gonavo ищет файлы на USB-накопителях, картах памяти и внешних дисках с файловыми системами NTFS, exFAT, FAT32 и FAT.

- Как только Windows назначает диску букву, Gonavo начинает фоновое сканирование. В это время можно искать файлы на внутренних дисках. При отключении диска Gonavo освобождает память, занятую его индексом.
- После входа в систему сочетание клавиш для вызова Gonavo становится доступно раньше. При перезапуске служба повторно использует сохранённые индексы внутренних дисков NTFS, если они ещё действительны.
- Список дисков в разделе «Настройки > Поиск» обновляется при подключении и отключении дисков. Прокрутка стала плавнее при смене направления вращения колёсика мыши.

### 한국어

이제 NTFS, exFAT, FAT32 또는 FAT로 포맷된 USB 드라이브, 메모리 카드 및 외장 디스크에서 파일을 검색할 수 있습니다.

- Windows에서 드라이브 문자를 할당하면 Gonavo가 백그라운드에서 자동으로 드라이브를 검사합니다. 검사 중에도 내장 드라이브를 검색할 수 있습니다. 드라이브를 분리하면 색인에 사용하던 메모리를 해제합니다.
- 로그인 후 더 빨리 단축키로 Gonavo를 열 수 있습니다. 서비스가 다시 시작될 때 저장된 내장 NTFS 드라이브 색인이 유효하면 그대로 사용합니다.
- 드라이브를 연결하거나 분리하면 설정 > 검색의 드라이브 목록이 자동으로 갱신됩니다. 마우스 휠의 방향을 바꿀 때도 더 부드럽게 스크롤됩니다.

### Español

Gonavo ya permite buscar archivos en memorias USB, tarjetas de memoria y discos externos con formato NTFS, exFAT, FAT32 o FAT.

- En cuanto Windows asigna una letra a la unidad, Gonavo la analiza en segundo plano. Mientras tanto, puedes buscar en las unidades internas. Al desconectar la unidad, Gonavo libera la memoria que ocupaba su índice.
- El lanzador responde antes al atajo de teclado tras iniciar sesión. Al reiniciarse, el servicio reutiliza los índices guardados de las unidades NTFS internas si siguen siendo válidos.
- La lista de unidades en Configuración > Búsqueda se actualiza al conectar o desconectar una unidad. El desplazamiento es más fluido al cambiar el sentido de giro de la rueda del ratón.

### Français

Gonavo peut désormais rechercher des fichiers sur les clés USB, les cartes mémoire et les disques externes au format NTFS, exFAT, FAT32 ou FAT.

- Dès que Windows attribue une lettre au lecteur, Gonavo l’analyse en arrière-plan. Vous pouvez continuer à chercher sur les disques internes. Lorsque vous débranchez le lecteur, Gonavo libère la mémoire occupée par son index.
- Le lanceur répond plus tôt au raccourci clavier après l’ouverture de session. Au redémarrage, le service réutilise les index enregistrés des disques NTFS internes s’ils sont encore valides.
- La liste des lecteurs dans Paramètres > Recherche se met à jour à chaque branchement ou débranchement. Le défilement est plus fluide quand vous changez le sens de rotation de la molette.

### Deutsch

Gonavo findet jetzt Dateien auf USB-Sticks, Speicherkarten und externen Laufwerken mit NTFS, exFAT, FAT32 oder FAT.

- Sobald Windows einen Laufwerksbuchstaben zuweist, durchsucht Gonavo das Laufwerk im Hintergrund. Währenddessen können Sie auf internen Laufwerken suchen. Beim Trennen des Laufwerks gibt Gonavo den Speicher für dessen Index frei.
- Nach der Anmeldung reagiert Gonavo früher auf die Tastenkombination. Beim Neustart verwendet der Dienst gespeicherte Indizes interner NTFS-Laufwerke erneut, sofern sie noch gültig sind.
- Beim Anschließen und Trennen von Laufwerken aktualisiert sich die Liste unter Einstellungen > Suche automatisch. Beim Richtungswechsel mit dem Mausrad läuft der Bildlauf flüssiger.

## v0.2.55

### Tiếng Việt

Sửa lỗi trình khởi chạy bị treo rồi thoát đột ngột khi chọn tệp, nhấn `Ctrl+Enter`, nhấn `Esc` hoặc bấm lại phím tắt lúc đang ở chế độ chuyển nhanh (Quick Switch) trên cả hộp thoại Windows chuẩn lẫn WacOS Finder.

- Kết thúc lượt mượn `RefCell` của hộp thoại đang hoạt động trước khi ẩn cửa sổ và trả tiêu điểm về hộp thoại, tránh lỗi xung đột mượn đệ quy khi Windows gửi thông điệp mất tiêu điểm đồng bộ.
- Đặt trạng thái cửa sổ về đã ẩn trước khi gọi `ShowWindow(SW_HIDE)` trong `hide_immediately` để không khởi động lại vòng hoạt ảnh đóng cửa sổ một cách dư thừa.

### English

Fixed a crash where the launcher froze and exited when picking a file, pressing `Ctrl+Enter`, pressing `Esc`, or toggling the shortcut while Quick Switch was active on both standard Windows and WacOS Finder dialogs.

- Released the active dialog `RefCell` borrow before hiding the launcher and returning focus to the dialog, preventing a re-entrant borrow panic when Windows delivers synchronous deactivation messages.
- Updated window presence to hidden before `ShowWindow(SW_HIDE)` in `hide_immediately` so deactivation does not restart a closing animation.

### 简体中文

修复在 Windows 标准对话框和 WacOS Finder 对话框中使用快速切换（Quick Switch）时，选择文件、按 `Ctrl+Enter`、按 `Esc` 或再次按快捷键导致启动器卡死并崩溃的问题。

- 在隐藏启动器并将焦点交回对话框之前先释放当前对话框的 `RefCell` 借用，避免 Windows 同步发送失焦消息时触发重入借用冲突。
- 在 `hide_immediately` 中先将窗口状态设为隐藏再调用 `ShowWindow(SW_HIDE)`，避免失焦回调重复启动关闭动画。

### 日本語

Windows 標準ダイアログおよび WacOS Finder ダイアログでクイック切替（Quick Switch）を使用中、ファイル選択や `Ctrl+Enter`、`Esc`、ショートカット再押下時にランチャーが固まって終了する不具合を修正しました。

- ランチャーを閉じてダイアログへフォーカスを戻す前にアクティブなダイアログの `RefCell` 借用を解放し、Windows の同期的な非アクティブ化メッセージによる再入パニックを防ぎました。
- `hide_immediately` で `ShowWindow(SW_HIDE)` の前にウィンドウ状態を非表示へ更新し、閉じアニメーションが不要に再開されないようにしました。

### Русский

Исправлено зависание и аварийное завершение лаунчера при выборе файла, нажатии `Ctrl+Enter`, `Esc` или повторном нажатии горячей клавиши в режиме быстрого перехода (Quick Switch) как в стандартных окнах Windows, так и в WacOS Finder.

- Заимствование `RefCell` активного диалога теперь освобождается до скрытия окна и возврата фокуса, что исключает повторное конфликтное заимствование при синхронном сообщении потери фокуса от Windows.
- В `hide_immediately` состояние окна переводится в скрытое до вызова `ShowWindow(SW_HIDE)`, чтобы потеря фокуса не запускала анимацию закрытия повторно.

### 한국어

Windows 기본 대화 상자와 WacOS Finder 대화 상자에서 빠른 전환(Quick Switch) 사용 중 파일을 선택하거나 `Ctrl+Enter`, `Esc`, 단축키를 다시 누를 때 런처가 멈추고 종료되던 오류를 수정했습니다.

- 창을 숨기고 대화 상자로 포커스를 돌려주기 전에 활성 대화 상자의 `RefCell` 대여를 먼저 해제해 Windows의 동기 비활성화 메시지에서 재진입 패닉이 발생하지 않도록 했습니다.
- `hide_immediately`에서 `ShowWindow(SW_HIDE)` 호출 전에 창 상태를 숨김으로 바꿔 닫기 애니메이션이 불필요하게 다시 시작되지 않게 했습니다.

### Español

Se corrigió un fallo por el que el lanzador se congelaba y cerraba al elegir un archivo, pulsar `Ctrl+Enter`, pulsar `Esc` o volver a pulsar el atajo con el cambio rápido (Quick Switch) activo tanto en diálogos estándar de Windows como en WacOS Finder.

- Se libera el préstamo `RefCell` del diálogo activo antes de ocultar el lanzador y devolver el foco al diálogo, evitando un fallo de préstamo reentrante cuando Windows envía mensajes síncronos de desactivación.
- Se marca el estado de la ventana como oculto antes de llamar a `ShowWindow(SW_HIDE)` en `hide_immediately` para que no se reinicie la animación de cierre.

### Français

Correction d’un plantage où le lanceur se figeait puis se fermait lors du choix d’un fichier, d’un appui sur `Ctrl+Enter`, `Esc` ou d’un nouvel appui sur le raccourci en mode changement rapide (Quick Switch), dans les boîtes de dialogue Windows comme dans WacOS Finder.

- L’emprunt `RefCell` de la boîte de dialogue active est désormais libéré avant de masquer le lanceur et de rendre le focus, ce qui évite un conflit d’emprunt réentrant lors des messages synchrones de désactivation de Windows.
- L’état de la fenêtre passe à masqué avant `ShowWindow(SW_HIDE)` dans `hide_immediately` afin de ne pas relancer l’animation de fermeture.

### Deutsch

Ein Absturz wurde behoben, bei dem der Launcher beim Auswählen einer Datei sowie bei `Ctrl+Enter`, `Esc` oder erneutem Drücken des Kürzels im Schnellwechsel (Quick Switch) sowohl in Windows-Standarddialogen als auch in WacOS Finder einfror und beendet wurde.

- Die `RefCell`-Ausleihe des aktiven Dialogs wird nun freigegeben, bevor der Launcher ausgeblendet und der Fokus zurückgegeben wird; dadurch tritt bei synchronen Deaktivierungsnachrichten von Windows kein erneuter Ausleihkonflikt mehr auf.
- In `hide_immediately` wird der Fensterstatus vor `ShowWindow(SW_HIDE)` auf ausgeblendet gesetzt, damit die Schließanimation nicht erneut startet.

## v0.2.54

### Tiếng Việt

Tính năng chuyển nhanh (Quick Switch) nay hỗ trợ cả hộp thoại chuẩn của Windows và hộp thoại Mở, Lưu, Chọn thư mục của WacOS Finder.

- Nhấn `Alt+Space` để xem các thư mục đang mở trong File Explorer và WacOS Finder. Gonavo ưu tiên cửa sổ vừa dùng, gộp các đường dẫn trùng nhau và bỏ qua thư mục chưa xác định được.
- Trong WacOS Finder, `Enter` chọn tệp hoặc thư mục sau khi Gonavo kiểm tra thư mục đích. Trong hộp thoại Lưu, Gonavo chỉ chuyển thư mục và giữ nguyên tên tệp đã nhập, kể cả tên tiếng Việt có dấu.
- Gonavo tạm dùng bộ nhớ tạm để chuyển đường dẫn cho WacOS Finder rồi khôi phục các định dạng có thể sao chép. Đường dẫn tạm thời không được thêm vào lịch sử bộ nhớ tạm.

### English

Quick Switch now supports Open, Save and Select Folder dialogs in WacOS Finder as well as standard Windows dialogs.

- Press `Alt+Space` to see folders open in File Explorer and WacOS Finder, with the most recently used windows first. Gonavo merges duplicate paths and skips folders it cannot identify.
- In WacOS Finder, `Enter` confirms a file or folder only after Gonavo checks the destination. In Save dialogs, it changes folders and keeps the filename you typed, including accented characters.
- Gonavo briefly uses the clipboard to pass the path to WacOS Finder, then restores the formats it can copy. The temporary path stays out of clipboard history.

### 简体中文

快速切换（Quick Switch）现已支持 WacOS Finder 的“打开”、“保存”和“选择文件夹”对话框，同时保留对 Windows 标准对话框的支持。

- 按 `Alt+Space` 可查看文件资源管理器和 WacOS Finder 中已打开的文件夹，最近使用的窗口排在前面。Gonavo 会合并重复路径，跳过无法确定位置的文件夹。
- 在 WacOS Finder 中按 `Enter` 时，Gonavo 会先核对目标文件夹，再确认所选文件或文件夹。在“保存”对话框中，只会切换文件夹，保留输入的文件名，包括带重音符号的字符。
- Gonavo 通过剪贴板将路径传给 WacOS Finder，随后恢复可复制的剪贴板格式。临时路径不会写入剪贴板历史记录。

### 日本語

クイック切替（Quick Switch）が、Windows 標準のダイアログに加え、WacOS Finder の「開く」「保存」「フォルダーの選択」にも対応しました。

- `Alt+Space` を押すと、エクスプローラーと WacOS Finder で開いているフォルダーが、最近使ったウィンドウから順に並びます。同じパスはまとめ、場所を特定できないフォルダーは表示しません。
- WacOS Finder で `Enter` を押すと、移動先を確認してからファイルやフォルダーの選択を確定します。「保存」ではフォルダーの移動だけを行い、アクセント記号を含むファイル名も入力したまま残します。
- WacOS Finder にパスを渡す際にクリップボードを一時的に使用し、コピー可能な形式のデータを復元します。パスはクリップボードの履歴に残りません。

### Русский

Быстрый переход (Quick Switch) теперь работает в окнах «Открыть», «Сохранить» и «Выбор папки» как в Windows, так и в WacOS Finder.

- Нажмите `Alt+Space`, чтобы увидеть открытые папки Проводника и WacOS Finder. Сначала идут окна, которыми пользовались недавно. Повторяющиеся пути объединяются, а папки с неопределённым путём пропускаются.
- При нажатии `Enter` в WacOS Finder Gonavo проверяет целевую папку перед подтверждением выбора файла или папки. В окне «Сохранить» меняется только папка, а введённое имя файла сохраняется вместе с диакритическими знаками.
- Gonavo ненадолго использует буфер обмена для передачи пути в WacOS Finder, затем восстанавливает данные в доступных для копирования форматах. Путь не попадает в журнал буфера обмена.

### 한국어

빠른 전환(Quick Switch)이 Windows 기본 대화 상자에 이어 WacOS Finder의 열기, 저장, 폴더 선택 대화 상자도 지원합니다.

- `Alt+Space`를 누르면 파일 탐색기와 WacOS Finder에서 열어 둔 폴더가 최근에 사용한 창부터 표시됩니다. 중복 경로는 하나로 합치고 위치를 확인할 수 없는 폴더는 건너뜁니다.
- WacOS Finder에서 `Enter`를 누르면 대상 폴더를 확인한 뒤 파일이나 폴더 선택을 확정합니다. 저장 대화 상자에서는 폴더만 바뀌며 발음 구별 기호를 포함한 파일 이름도 입력한 그대로 유지됩니다.
- Gonavo는 클립보드를 잠시 사용해 WacOS Finder에 경로를 전달한 뒤 복사 가능한 형식의 데이터를 복원합니다. 임시 경로는 클립보드 기록에 남지 않습니다.

### Español

El cambio rápido (Quick Switch) ya funciona en los diálogos Abrir, Guardar y Seleccionar carpeta de WacOS Finder y en los diálogos estándar de Windows.

- Pulsa `Alt+Space` para ver las carpetas abiertas en el Explorador de archivos y WacOS Finder. Las ventanas más recientes aparecen primero. Gonavo agrupa las rutas duplicadas y omite las carpetas que no puede identificar.
- Al pulsar `Enter` en WacOS Finder, Gonavo comprueba la carpeta de destino antes de confirmar la selección del archivo o la carpeta. En Guardar, solo cambia de carpeta y conserva el nombre escrito, incluidas las tildes.
- Gonavo usa el portapapeles un instante para enviar la ruta a WacOS Finder y luego restaura los formatos que puede copiar. La ruta temporal queda fuera del historial del portapapeles.

### Français

Le changement rapide (Quick Switch) prend désormais en charge les boîtes de dialogue Ouvrir, Enregistrer et Sélectionner un dossier de WacOS Finder en plus de celles de Windows.

- Appuyez sur `Alt+Space` pour afficher les dossiers ouverts dans l’Explorateur de fichiers et WacOS Finder, en commençant par les fenêtres utilisées le plus récemment. Gonavo regroupe les chemins identiques et omet les dossiers qu’il ne peut pas identifier.
- Dans WacOS Finder, la touche `Enter` confirme le choix du fichier ou du dossier après vérification du dossier de destination. Dans la boîte de dialogue Enregistrer, seul le dossier change. Le nom saisi conserve tous ses accents.
- Gonavo utilise brièvement le presse-papiers pour transmettre le chemin à WacOS Finder, puis rétablit les formats qu’il a pu copier. Le chemin temporaire ne figure pas dans l’historique du presse-papiers.

### Deutsch

Der Schnellwechsel (Quick Switch) unterstützt jetzt neben den Windows-Standarddialogen auch die Dialoge „Öffnen“, „Speichern“ und „Ordner auswählen“ von WacOS Finder.

- Mit `Alt+Space` sehen Sie die offenen Ordner aus dem Datei-Explorer und WacOS Finder. Die zuletzt verwendeten Fenster stehen oben. Gonavo fasst doppelte Pfade zusammen und lässt Ordner aus, deren Pfad sich nicht eindeutig bestimmen lässt.
- Wenn Sie in WacOS Finder `Enter` drücken, prüft Gonavo vor dem Bestätigen der Datei- oder Ordnerauswahl den Zielordner. Im Dialog „Speichern“ wechselt nur der Ordner. Der eingegebene Dateiname bleibt samt Sonderzeichen erhalten.
- Gonavo übergibt den Pfad kurz über die Zwischenablage an WacOS Finder und stellt danach die kopierbaren Formate wieder her. Der temporäre Pfad erscheint nicht im Zwischenablageverlauf.

## v0.2.53

### Tiếng Việt

Thêm tính năng chuyển nhanh (Quick Switch) ngay trong hộp thoại Mở, Lưu và Chọn thư mục của các ứng dụng Windows, tự hiện các thư mục File Explorer đang mở mà không cần tiêm DLL hay chạy tiến trình hook nền.

- Khi nhấn phím tắt Gonavo lúc một hộp thoại Mở, Lưu hoặc Chọn thư mục đang hoạt động, Gonavo tự chuyển sang chế độ tìm tệp/thư mục kèm nhãn trạng thái (`Mở`, `Lưu`, `Thư mục`) và liệt kê trước các thẻ File Explorer đang mở (xếp theo cửa sổ mới dùng nhất).
- Nhấn `Enter` để nhảy hộp thoại tới thư mục hoặc chọn trực tiếp tệp trong hộp thoại Mở; trong hộp thoại Lưu, chọn tệp hay thư mục đều chỉ nhảy tới thư mục đó và giữ nguyên tên tệp bạn đã gõ (không ghi đè nhầm). Nhấn `Ctrl+Enter` để nhảy tới thư mục chứa tệp, `Backspace` khi ô tìm trống để quay lại tìm kiếm đầy đủ.
- Hỗ trợ đường dẫn tiếng Việt Unicode đầy đủ không chạm vào bộ nhớ tạm, giữ 0% CPU và không tăng RAM nền khi rảnh; thêm công tắc bật/tắt trong Cài đặt > Tìm kiếm và lệnh `gonavo enable/disable dialog-switch`.

### English

Added Quick Switch for Windows Open, Save and Select Folder dialogs, showing your currently open File Explorer folders on demand with zero DLL injection or background hook processes.

- Pressing the Gonavo shortcut while a standard Windows Open, Save or Select Folder dialog is active opens file search with a dialog badge (`Open`, `Save`, `Folder`) and lists your open File Explorer tabs first, ordered by most recently used window.
- Press `Enter` to jump the dialog to a folder or pick a file directly in Open dialogs; in Save dialogs, picking either a folder or a file jumps safely to that folder while preserving your typed filename. Press `Ctrl+Enter` to jump to a file's parent folder, or `Backspace` on an empty box to return to full search.
- Supports full Unicode paths without touching the clipboard, adds zero idle CPU or memory overhead, and can be toggled in Settings > Search or via `gonavo enable/disable dialog-switch`.

### 简体中文

新增 Windows 打开、保存与选择文件夹对话框快捷切换功能（Quick Switch），按需列出当前已打开的资源管理器文件夹，无需 DLL 注入或常驻 Hook 进程。

- 当“打开”、“保存”或“选择文件夹”对话框处于前台时，按下 Gonavo 快捷键即可进入带状态标签（`打开`、`保存`、`文件夹`）的文件搜索模式，并优先列出最近使用的资源管理器标签页路径。
- 按 `Enter` 跳转到目标文件夹或在打开对话框中直接选中文件；在保存对话框中选择文件或文件夹只会跳转到对应目录并完整保留已输入的文件名，避免误覆盖。按 `Ctrl+Enter` 跳转到文件所在目录，搜索框为空时按 `Backspace` 可切回普通搜索。
- 完整支持 Unicode 路径且不占用剪贴板，空闲时零额外 CPU 与内存占用；可在设置 > 搜索或通过 `gonavo enable/disable dialog-switch` 开关。

### 日本語

Windows の「開く」「保存」「フォルダーの選択」ダイアログで使えるクイック切替（Quick Switch）を追加しました。DLL インジェクションや常駐フックを使わず、開いているエクスプローラーのフォルダーへ素早く移動できます。

- 標準のファイルダイアログがアクティブな状態で Gonavo のショートカットを押すと、ダイアログバッジ（`開く`・`保存`・`フォルダー`）付きでファイル検索が開き、開いているエクスプローラーのタブを最近使った順に表示します。
- `Enter` でフォルダーへ移動または「開く」ダイアログでファイルを直接選択できます。「保存」ダイアログではファイルを選んでも上書きせず親フォルダーへ移動し、入力済みのファイル名を保持します。`Ctrl+Enter` でファイルの親フォルダーへ移動、空欄で `Backspace` を押すと通常検索へ戻ります。
- クリップボードを使わずに Unicode パスへ完全対応し、待機時の CPU・メモリ負荷は増えません。設定 > 検索 または `gonavo enable/disable dialog-switch` で切り替えられます。

### Русский

Добавлен быстрый переход (Quick Switch) в стандартных окнах Windows «Открыть», «Сохранить» и «Выбор папки» со списком открытых вкладок Проводника без внедрения DLL и фоновых хуков.

- При нажатии горячей клавиши Gonavo поверх диалога файла открывается поиск файлов с меткой режима (`Открыть`, `Сохранить`, `Папка`), а вверху сразу показаны открытые папки Проводника в порядке последнего использования.
- Клавиша `Enter` переводит диалог в выбранную папку или сразу выбирает файл в окне «Открыть»; в окне «Сохранить» выбор файла безопасно переходит в его папку с сохранением введённого имени файла. `Ctrl+Enter` переходит в папку файла, а `Backspace` при пустом поле возвращает обычный поиск.
- Полная поддержка Unicode-путей без использования буфера обмена и нулевая нагрузка в простое; переключатель добавлен в Настройки > Поиск и в `gonavo enable/disable dialog-switch`.

### 한국어

Windows 열기, 저장, 폴더 선택 대화 상자에서 바로 경로를 바꾸고 파일을 고르는 빠른 전환(Quick Switch) 기능을 추가했습니다. DLL 인젝션이나 상주 훅 프로세스 없이 열려 있는 파일 탐색기 폴더를 즉시 표시합니다.

- 열기, 저장 또는 폴더 선택 대화 상자가 활성화된 상태에서 Gonavo 단축키를 누르면 대화 상자 배지(`열기`, `저장`, `폴더`)와 함께 파일 검색이 열리며 최근 사용한 탐색기 탭 폴더가 맨 위에 표시됩니다.
- `Enter`로 폴더로 이동하거나 열기 대화 상자에서 파일을 바로 선택할 수 있으며, 저장 대화 상자에서는 파일을 선택해도 덮어쓰지 않고 해당 폴더로 이동하며 입력한 파일 이름을 유지합니다. `Ctrl+Enter`는 파일의 상위 폴더로 이동하고, 빈 입력창에서 `Backspace`를 누르면 일반 검색으로 돌아갑니다.
- 클립보드를 건드리지 않고 전체 유니코드 경로를 지원하며 유휴 시 CPU와 메모리 추가 사용이 없습니다. 설정 > 검색 또는 `gonavo enable/disable dialog-switch`로 켜고 끌 수 있습니다.

### Español

Se añadió el cambio rápido (Quick Switch) para los diálogos Abrir, Guardar y Seleccionar carpeta de Windows, mostrando al instante las carpetas abiertas en el Explorador sin inyección de DLL ni procesos hook en segundo plano.

- Al pulsar el atajo de Gonavo sobre un diálogo estándar de archivo, se abre la búsqueda de archivos con una etiqueta de modo (`Abrir`, `Guardar`, `Carpeta`) y aparecen primero las pestañas abiertas del Explorador ordenadas por uso reciente.
- Pulsa `Enter` para ir a una carpeta o elegir directamente un archivo en Abrir; en Guardar, elegir un archivo o carpeta navega con seguridad a esa carpeta conservando el nombre de archivo escrito. `Ctrl+Enter` salta a la carpeta del archivo y `Backspace` con la caja vacía vuelve a la búsqueda normal.
- Compatible con rutas Unicode completas sin tocar el portapapeles ni añadir consumo en reposo; se puede activar o desactivar en Configuración > Búsqueda o con `gonavo enable/disable dialog-switch`.

### Français

Ajout de l'accès rapide (Quick Switch) dans les boîtes de dialogue Ouvrir, Enregistrer et Sélectionner un dossier de Windows, avec affichage à la demande des dossiers ouverts dans l'Explorateur sans injection de DLL ni processus hook en arrière-plan.

- Appuyer sur le raccourci Gonavo lorsqu'une boîte de dialogue de fichier est active ouvre la recherche de fichiers avec un badge (`Ouvrir`, `Enregistrer`, `Dossier`) et affiche en premier les onglets ouverts de l'Explorateur par ordre d'utilisation récente.
- Appuyez sur `Enter` pour ouvrir un dossier ou sélectionner directement un fichier dans Ouvrir ; dans Enregistrer, choisir un fichier ou un dossier bascule vers ce dossier tout en conservant le nom de fichier saisi. `Ctrl+Enter` ouvre le dossier parent du fichier et `Backspace` sur un champ vide revient à la recherche complète.
- Prend en charge tous les chemins Unicode sans modifier le presse-papiers et sans surcoût au repos ; désactivable dans Paramètres > Recherche ou via `gonavo enable/disable dialog-switch`.

### Deutsch

Schnellwechsel (Quick Switch) für Windows-Dialoge zum Öffnen, Speichern und Ordnerwählen hinzugefügt, inklusive der aktuell geöffneten Explorer-Ordner ohne DLL-Injektion oder Hintergrund-Hook-Prozesse.

- Wird das Gonavo-Kürzel bei aktivem Datei-Dialog gedrückt, startet die Dateisuche mit Dialog-Badge (`Öffnen`, `Speichern`, `Ordner`) und zeigt zuerst die geöffneten Explorer-Tabs in Reihenfolge der letzten Nutzung.
- `Enter` springt in den Ordner oder wählt im Öffnen-Dialog direkt die Datei; im Speichern-Dialog wechselt auch die Auswahl einer Datei sicher in deren Ordner und behält den eingegebenen Dateinamen bei. `Ctrl+Enter` springt zum übergeordneten Ordner einer Datei, `Backspace` im leeren Feld kehrt zur normalen Suche zurück.
- Volle Unicode-Pfadunterstützung ohne Zwischenablage und ohne zusätzliche Ruhe-Last; umschaltbar unter Einstellungen > Suche oder per `gonavo enable/disable dialog-switch`.

## v0.2.52

### Tiếng Việt

Sửa lỗi bỏ sót tệp trùng tên và cải thiện thứ tự ưu tiên kết quả tìm kiếm theo độ sâu đường dẫn cùng thời gian sửa đổi gần nhất.

- Bỏ giới hạn cắt cứng tối đa 2 tệp trùng tên trong trình khởi chạy: thay bằng gom mềm hai lượt (ưu tiên tới 10 bản trùng khi khớp chính xác tên tệp, 5 bản khi khớp tiền tố/phần gốc tên, và tự lấp đầy phần dư khi danh sách còn chỗ) cùng nâng trần kết quả lên 30 mục mỗi ổ và trên giao diện.
- Ưu tiên tệp nằm ở đường dẫn nông hơn (như gốc ổ đĩa `D:\` và các thư mục người dùng `Desktop`, `Documents`, `Downloads`) và tệp mới sửa đổi hoặc mới tạo hơn ở cả chỉ mục dịch vụ lẫn trình khởi chạy, bỏ so sánh đường dẫn phân biệt hoa thường gây lệch thứ tự.
- Thêm cờ `FILE_SHARE_DELETE` khi kiểm tra quyền truy cập tệp trong dịch vụ để tránh cản trở tiến trình khác đổi tên hoặc xoay vòng tệp nhật ký.

### English

Fixed missing duplicate-named files in launcher search and improved result ranking to prefer shallower paths and more recently modified files.

- Replaced the hard two-copy cap per filename in the launcher with two-pass soft deduplication (allowing up to 10 copies for exact full-name matches, 5 for prefix/stem matches, and backfilling overflow whenever slots remain) and raised the per-drive and launcher result limits to 30.
- Ranked shallower paths (such as drive roots like `D:\` and user folders like `Desktop`, `Documents`, `Downloads`) and more recently modified or newly created files ahead of deeper, older duplicates in both the service index and the launcher, removing case-sensitive path tie-breaking.
- Added `FILE_SHARE_DELETE` to service visibility probes so checking access does not block other processes from renaming or rotating active files.

### 简体中文

修复启动器搜索中同名文件被漏掉的问题，并改进排序以优先显示更浅路径和最近修改的文件。

- 移除启动器中同名文件最多显示 2 个的硬性限制，改为两阶段软去重（完全匹配文件名最多先显示 10 个，前缀或主文件名匹配最多 5 个，列表有空位时继续补足其余同名项），并将每盘与启动器结果上限提升至 30 条。
- 在索引服务与启动器排序中优先展示更浅路径（如磁盘根目录 `D:\` 与用户目录 `Desktop`、`Documents`、`Downloads`）以及最近修改或新建的文件，移除区分大小写的路径排序偏差。
- 在服务的访问检查中添加 `FILE_SHARE_DELETE`，避免影响其他进程重命名或轮转正在使用的文件。

### 日本語

ランチャー検索で同名ファイルが抜け落ちる不具合を修正し、浅いパスや最近更新されたファイルを優先して並べるように改善しました。

- ランチャーの同名ファイル上限（2件固定）を廃止し、2段階のソフト重複調整（完全一致は最大10件、前方・語幹一致は最大5件を優先し、空き枠があれば残りも補完）へ変更するとともに、ドライブ別およびランチャーの表示上限を30件に引き上げました。
- サービス索引とランチャーの双方で、浅いパス（ドライブ直下 `D:\` や `Desktop`・`Documents`・`Downloads` など）および更新・作成が新しいファイルを優先し、大文字小文字を区別するパス比較による順序ずれを解消しました。
- サービスのアクセス確認に `FILE_SHARE_DELETE` を追加し、他プロセスによるファイル名変更やログローテーションを妨げないようにしました。

### Русский

Исправлен пропуск файлов с одинаковыми именами в поиске и улучшено ранжирование с приоритетом более коротких путей и недавно изменённых файлов.

- Жёсткое ограничение в 2 файла с одинаковым именем заменено мягкой двухпроходной группировкой (до 10 совпадений при точном имени, до 5 при совпадении по префиксу или основе и дозаполнение оставшихся мест), а лимит результатов на диск и в лаунчере увеличен до 30.
- В индексе службы и в лаунчере приоритет теперь отдаётся более неглубоким путям (корню диска `D:\` и папкам пользователя `Desktop`, `Documents`, `Downloads`) и более новым файлам, убрана регистрозависимая сортировка путей.
- В проверки видимости службы добавлен флаг `FILE_SHARE_DELETE`, чтобы не мешать другим процессам переименовывать или ротировать открытые файлы.

### 한국어

런처 검색에서 같은 이름의 파일이 누락되는 문제를 수정하고, 경로가 얕고 최근에 수정된 파일이 먼저 나오도록 정렬을 개선했습니다.

- 런처의 동일 파일명 2개 하드 제한을 2단계 소프트 중복 정리로 교체해(전체 이름 일치 최대 10개, 접두사/이름 일치 최대 5개 우선 표시 후 빈자리에 나머지 채움) 누락을 없애고 드라이브별 및 런처 결과 한도를 30개로 늘렸습니다.
- 서비스 인덱스와 런처 모두에서 얕은 경로(`D:\` 루트와 `Desktop`, `Documents`, `Downloads` 등 사용자 폴더)와 최근 수정·생성된 파일을 우선 배치하고 대소문자 구분 경로 비교로 인한 순서 왜곡을 제거했습니다.
- 서비스 접근 권한 확인에 `FILE_SHARE_DELETE`를 추가해 다른 프로세스의 파일 이름 변경이나 로그 회전을 방해하지 않도록 했습니다.

### Español

Se corrigió la omisión de archivos con el mismo nombre en la búsqueda y se mejoró la clasificación para priorizar rutas menos profundas y archivos modificados recientemente.

- Se reemplazó el límite fijo de 2 copias por nombre en el lanzador por una deduplicación suave en dos pasadas (hasta 10 copias en coincidencias exactas de nombre completo, 5 en prefijo o raíz y relleno automático del espacio restante) y se elevó el límite a 30 resultados por unidad y en la lista.
- Se priorizaron rutas más cercanas a la raíz (como `D:\` y carpetas de usuario `Desktop`, `Documents`, `Downloads`) y archivos más recientes tanto en el índice del servicio como en el lanzador, eliminando el desempate sensible a mayúsculas.
- Se añadió `FILE_SHARE_DELETE` a las comprobaciones de visibilidad del servicio para no bloquear el renombrado o rotación de archivos por otros procesos.

### Français

Correction des fichiers homonymes manquants dans la recherche et amélioration du classement pour privilégier les chemins peu profonds et les fichiers récemment modifiés.

- Remplacement de la limite stricte de 2 fichiers par nom dans le lanceur par une déduplication souple en deux passes (jusqu'à 10 résultats pour une correspondance exacte du nom complet, 5 pour un préfixe ou radical, puis remplissage des places restantes) et passage de la limite à 30 résultats par disque et dans la liste.
- Priorité donnée aux chemins plus courts (racine de disque `D:\` et dossiers utilisateur `Desktop`, `Documents`, `Downloads`) ainsi qu'aux fichiers récents dans l'index du service et le lanceur, sans tri sensible à la casse.
- Ajout de `FILE_SHARE_DELETE` lors des vérifications d'accès du service afin de ne pas bloquer le renommage ou la rotation de fichiers par d'autres processus.

### Deutsch

Behoben, dass gleichnamige Dateien in der Suche ausgelassen wurden, und die Rangfolge zugunsten flacherer Pfade und zuletzt geänderter Dateien verbessert.

- Das feste Limit von 2 Treffern pro Dateiname wurde im Launcher durch eine zweistufige weiche Gruppierung ersetzt (bis zu 10 Treffer bei exaktem Dateinamen, 5 bei Präfix- oder Stamm-Treffern, danach Auffüllen freier Plätze) und das Ergebnislimit pro Laufwerk und im Launcher auf 30 erhöht.
- Sowohl der Dienstindex als auch der Launcher bevorzugen nun flachere Pfade (etwa Laufwerksstamm `D:\` und Benutzerordner wie `Desktop`, `Documents`, `Downloads`) sowie neuer geänderte oder erstellte Dateien ohne groß-/kleinschreibungsabhängigen Pfadvergleich.
- `FILE_SHARE_DELETE` bei Sichtbarkeitsprüfungen des Dienstes ergänzt, damit andere Prozesse Dateien ungehindert umbenennen oder rotieren können.

## v0.2.51

### Tiếng Việt

Nâng cấp quang học Kính lỏng theo mô hình thấu kính lồi khúc xạ Snell thực tế, thêm thanh trượt tùy chỉnh độ trong/đục của kính (Trong đến Đục) trong Cài đặt > Chung, và hỗ trợ tự thêm từ khóa tìm kiếm web riêng trong `sites.ini`.

- Nâng cấp shader `src/lens.hlsl` theo đường cong thấu kính lồi và định luật khúc xạ Snell với dải viền cong trong suốt, tán sắc nhẹ, ánh sáng phản chiếu hai góc đối diện sắc nét và loại bỏ nét viền xám đục ở chế độ Sáng.
- Thêm thanh trượt "Độ đục kính" (`glass_tint` từ `0%` Trong suốt tới `100%` Đục rõ chữ, mặc định `45%`) trong Cài đặt > Chung cho cả Kính lỏng lẫn Kính mờ chuẩn, cập nhật trực tiếp ngay khi kéo.
- Hỗ trợ tùy chỉnh từ khóa tìm web riêng trong tệp `sites.ini` cạnh `settings.ini` (mở nhanh bằng nút Chỉnh sửa trong Cài đặt > Tìm kiếm, hỗ trợ mẫu `{query}`, `{0}`, `%s`, tự loại bỏ đường dẫn không phải `http`/`https`), đồng thời sửa lỗi tính chiều cao cuộn trang Tìm kiếm.

### English

Upgraded Liquid Glass optics to a convex squircle Snell refraction shader, added a continuous Glass tint slider (Clear to Tinted) in Settings > General, and added custom web search keywords via `sites.ini`.

- Rebuilt `src/lens.hlsl` around a convex bezel profile and Snell's law refraction with a clearer refractive outer meniscus, subtle chromatic dispersion, dual-diagonal specular rim highlights and cleaner Light mode edges without muddy grey outlines.
- Added a "Glass tint" slider (`glass_tint` from `0%` Clear to `100%` Tinted, default `45%`) in Settings > General for both Liquid Glass and Standard Glass, letting users tune transparency versus readability live.
- Added custom web search keywords stored in `sites.ini` next to `settings.ini` (opened from Settings > Search > Edit, supporting `{query}`, `{0}` and `%s` placeholders with `http`/`https` validation), and fixed Search page scroll height calculation.

### 简体中文

升级液态玻璃着色器为凸面超椭圆斯涅尔折射光学模型，在设置 > 常规中新增玻璃不透明度滑块（通透到磨砂），并支持通过 `sites.ini` 自定义网页搜索关键词。

- 重写 `src/lens.hlsl` 凸面边缘折射与斯涅尔定律曲线，边缘透亮折射更真实，搭配对角双高光与柔和色散，去除浅色模式下的灰暗外框。
- 在设置 > 常规中新增“玻璃不透明度”滑块（`0%` 通透至 `100%` 磨砂，默认 `45%`），同时支持液态玻璃与标准毛玻璃并实时生效。
- 支持在 `settings.ini` 同级的 `sites.ini` 中自定义网页搜索关键词（可在设置 > 搜索中一键打开编辑，支持 `{query}`、`{0}`、`%s`），并修复搜索设置页滚动高度计算。

### 日本語

リキッドグラスを凸面スーパー楕円とスネルの法則に基づく屈折シェーダーへ刷新し、設定 > 一般にガラスの濃さスライダー（クリア〜濃いめ）を追加、さらに `sites.ini` によるカスタム Web 検索キーワードに対応しました。

- `src/lens.hlsl` に凸面ベゼル曲線とスネル屈折、透明度の高い屈折リム、対角デュアルスペキュラハイライトを導入し、ライトモードの暗い輪郭を解消しました。
- 設定 > 一般に「ガラスの濃さ」スライダー（`0%` クリア〜`100%` 濃いめ、既定 `45%`）を追加し、リキッドグラスと標準グラスの両方で透過度と視認性を自在に調整できます。
- `settings.ini` と同じフォルダの `sites.ini` で独自の Web 検索キーワードを定義でき（設定 > 検索の「編集」から開けます、`{query}`・`{0}`・`%s` 対応）、検索設定ページのスクロール高さ計算も修正しました。

### Русский

Обновлена оптика «Жидкого стекла» на выпуклый шейдер с преломлением по закону Снелла, добавлен ползунок плотности стекла (Прозрачное - Плотное) в Настройках > Общие и поддержка пользовательских ключевых слов веб-поиска в `sites.ini`.

- Переработан шейдер `src/lens.hlsl`: выпуклый профиль кромки, преломление по закону Снелла, прозрачная преломляющая кромка, двойные диагональные блики и чистый край в светлой теме без серой обводки.
- В Настройки > Общие добавлен ползунок «Плотность стекла» (от `0%` до `100%`, по умолчанию `45%`) для «Жидкого стекла» и «Обычного стекла».
- Добавлены пользовательские ключевые слова веб-поиска в `sites.ini` рядом с `settings.ini` (кнопка «Открыть» в Настройках > Поиск, поддержка `{query}`, `{0}`, `%s`), исправлен расчёт прокрутки страницы «Поиск».

### 한국어

리퀴드 글래스 셰이더를 볼록 곡면 스넬 굴절 광학 모델로 업그레이드하고, 설정 > 일반에 유리 농도 슬라이더(투명~진하게)와 `sites.ini` 기반 사용자 지정 웹 검색 키워드를 추가했습니다.

- `src/lens.hlsl`을 볼록 베젤 곡선과 스넬 법칙 굴절, 맑은 외곽 굴절 림, 대각선 이중 반사광으로 개선하고 라이트 모드의 탁한 회색 테두리를 제거했습니다.
- 설정 > 일반에 "유리 농도" 슬라이더(`0%` 투명 ~ `100%` 진하게, 기본값 `45%`)를 추가해 리퀴드 글래스와 기본 글래스 모두에서 투명도와 가독성을 조절할 수 있습니다.
- `settings.ini` 옆 `sites.ini`로 사용자 지정 웹 키워드(설정 > 검색 > 편집, `{query}`/`{0}`/`%s` 지원)를 추가하고 검색 설정 페이지 스크롤 높이 계산을 수정했습니다.

### Español

Se actualizó la óptica de Cristal líquido a un sombreador convexo con refracción de Snell, se añadió un deslizador continuo de tinte del cristal (Claro a Opaco) en Configuración > General y palabras clave web personalizadas mediante `sites.ini`.

- Se renovó `src/lens.hlsl` con perfil convexo, ley de Snell, borde exterior refractante más nítido, reflejos especulares diagonales dobles y contorno limpio en modo Claro sin bordes grises.
- Se añadió el deslizador «Tinte del cristal» (`0%` Claro a `100%` Opaco, predeterminado `45%`) en Configuración > General para Cristal líquido y Cristal estándar.
- Se añadieron palabras clave web personalizadas en `sites.ini` junto a `settings.ini` (botón Editar en Configuración > Búsqueda, compatible con `{query}`, `{0}` y `%s`) y se corrigió la altura de desplazamiento en la página de Búsqueda.

### Français

L’optique de Verre liquide passe à une réfraction de Snell sur profil convexe, avec un curseur continu de teinte du verre (Clair à Teinté) dans Paramètres > Général et des mots-clés de recherche web personnalisés via `sites.ini`.

- Refonte de `src/lens.hlsl` avec profil de bord convexe, réfraction de Snell, bordure réfringente claire, reflets spéculaires diagonaux et contour propre en mode Clair sans liseré gris terne.
- Ajout du curseur « Teinte du verre » (`0%` Clair à `100%` Teinté, par défaut `45%`) dans Paramètres > Général pour Verre liquide et Verre standard.
- Ajout des mots-clés web personnalisés dans `sites.ini` à côté de `settings.ini` (bouton Modifier dans Paramètres > Recherche, formats `{query}`, `{0}` et `%s`) et correction de la hauteur de défilement de la page Recherche.

### Deutsch

Die Flüssigglas-Optik wurde auf einen konvexen Snell-Brechungs-Shader aktualisiert, ein stufenloser Schieberegler für die Glastönung (Klar bis Getönt) unter Einstellungen > Allgemein ergänzt und eigene Web-Suchkürzel über `sites.ini` hinzugefügt.

- `src/lens.hlsl` nutzt nun ein konvexes Kantenprofil mit Snell-Brechung, klarer lichtbrechender Kante, doppelten diagonalen Glanzlichtern und sauberem Rand im hellen Modus ohne graue Kontur.
- Neuer Schieberegler „Glastönung“ (`0%` Klar bis `100%` Getönt, Standard `45%`) unter Einstellungen > Allgemein für Flüssigglas und Standard-Glas.
- Eigene Web-Suchkürzel in `sites.ini` neben `settings.ini` (über Einstellungen > Suche > Öffnen, unterstützt `{query}`, `{0}` und `%s`) sowie korrigierte Scrollhöhe der Suchseite.

## v0.2.50

### Tiếng Việt

Thêm tiện ích tích hợp Từ điển và dịch nhanh hai chiều (Anh - Việt và ngôn ngữ giao diện) viết thuần bằng Rust, kèm công tắc bật/tắt trong Cài đặt > Tìm kiếm và hỗ trợ đọc từ điển StarDict ngoại tuyến (`.ifo`, `.idx`, `.dict`, `.dict.dz`) tương thích GoldenDict mà không cần thêm hệ thống plugin hay runtime nặng.

- Gõ `dict`, `td`, `tr`, `ev` (Anh -> Việt), `ve` (Việt -> Anh), `en` hoặc `vi` kèm từ hoặc cụm từ để xem ngay nghĩa chính, phiên âm IPA và các nhóm từ loại trực tiếp trong cửa sổ Gonavo; nhấn `Enter` hoặc `Ctrl+C` để sao chép nghĩa.
- Hỗ trợ đọc từ điển StarDict ngoại tuyến đặt trong thư mục `dictionaries` cạnh `settings.ini` (tự giải nén khối `dictzip` `.dict.dz` bằng `flate2` có sẵn, ưu tiên dùng trước khi gọi mạng).
- Thêm nhóm "Tiện ích tích hợp" với công tắc bật/tắt "Từ điển và dịch nhanh" trong Cài đặt > Tìm kiếm (và lệnh `gonavo enable/disable dictionary`), giữ 0 byte RAM nền khi không dùng và tự xóa bộ đệm tra từ sau 15 giây ẩn.

### English

Added a built-in, pure-Rust Dictionary & Translate extension supporting bidirectional lookups (English <-> Vietnamese and interface language), a toggle in Settings > Search, and offline StarDict dictionary support (`.ifo`, `.idx`, `.dict`, `.dict.dz`) compatible with GoldenDict without adding a heavy plugin runtime.

- Type `dict`, `td`, `tr`, `ev` (EN -> VI), `ve` (VI -> EN), `en` or `vi` followed by a word or phrase to view the primary translation, IPA phonetics and part-of-speech entries directly in Gonavo; press `Enter` or `Ctrl+C` to copy any result.
- Reads offline StarDict dictionaries placed in the `dictionaries` folder next to `settings.ini`, including random-access `.dict.dz` dictzip archives using the existing `flate2` dependency, preferring offline entries before any network lookup.
- Added a "Built-in extensions" section with a "Dictionary & Translate" toggle in Settings > Search (and `gonavo enable/disable dictionary`), keeping 0 idle background RAM and clearing the lookup cache after 15 seconds hidden.

### 简体中文

新增纯 Rust 实现的内置“词典与快速翻译”扩展，支持双向查词（英语与越南语及界面语言），在设置 > 搜索中提供独立开关，并兼容 GoldenDict 使用的离线 StarDict 词典（`.ifo`、`.idx`、`.dict`、`.dict.dz`），无需引入沉重的插件运行时。

- 输入 `dict`、`td`、`tr`、`ev`、`ve`、`en` 或 `vi` 加词语即可直接在 Gonavo 中查看释义、IPA 音标与词性分组，按 `Enter` 或 `Ctrl+C` 复制结果。
- 支持读取放在 `settings.ini` 同级 `dictionaries` 文件夹中的离线 StarDict 词典（含 `.dict.dz` 分块压缩），优先返回离线结果。
- 在设置 > 搜索中新增“内置扩展”分组与“词典与快速翻译”开关（支持 `gonavo enable/disable dictionary`），后台待机 0 内存占用，隐藏 15 秒后自动清空缓存。

### 日本語

重いプラグインランタイムを追加せず、純 Rust 製で双方向翻訳（英語とベトナム語および表示言語）に対応した内蔵拡張機能「辞書とクイック翻訳」を追加し、GoldenDict 互換のオフライン StarDict 辞書（`.ifo`・`.idx`・`.dict`・`.dict.dz`）と設定 > 検索のオン/オフ切り替えに対応しました。

- `dict`・`td`・`tr`・`ev`・`ve`・`en`・`vi` に続けて単語やフレーズを入力すると、訳語・IPA 発音記号・品詞別の意味を Gonavo 内に直接表示し、`Enter` または `Ctrl+C` でコピーできます。
- `settings.ini` と同じ場所の `dictionaries` フォルダに置いたオフライン StarDict 辞書（`.dict.dz` を含む）をオンライン検索より優先して読み込みます。
- 設定 > 検索に「内蔵拡張機能」セクションと「辞書とクイック翻訳」スイッチ（および `gonavo enable/disable dictionary`）を追加し、非表示 15 秒後にキャッシュを解放します。

### Русский

Добавлено встроенное расширение на чистом Rust «Словарь и перевод» с двусторонним переводом, переключателем в Настройках > Поиск и поддержкой офлайн-словарей StarDict (`.ifo`, `.idx`, `.dict`, `.dict.dz`), совместимых с GoldenDict, без тяжёлой среды плагинов.

- Введите `dict`, `td`, `tr`, `ev`, `ve`, `en` или `vi` и слово/фразу, чтобы увидеть перевод, транскрипцию IPA и значения по частям речи прямо в Gonavo; `Enter` или `Ctrl+C` копирует результат.
- Поддерживаются офлайн-словари StarDict в папке `dictionaries` рядом с `settings.ini` (включая `.dict.dz` с поблочной распаковкой `dictzip`), с приоритетом перед сетевым запросом.
- В Настройки > Поиск добавлен раздел «Встроенные расширения» с переключателем «Словарь и перевод» (и командой `gonavo enable/disable dictionary`); кэш очищается через 15 секунд в скрытом состоянии.

### 한국어

무거운 플러그인 런타임 없이 순수 Rust로 구현한 내장 확장 기능 "사전 및 빠른 번역"(양방향 번역)을 추가하고, 설정 > 검색의 토글과 GoldenDict 호환 오프라인 StarDict 사전(`.ifo`, `.idx`, `.dict`, `.dict.dz`) 읽기를 지원합니다.

- `dict`, `td`, `tr`, `ev`, `ve`, `en`, `vi` 뒤에 단어 또는 문장을 입력하면 주요 뜻, IPA 발음 기호, 품사별 번역을 Gonavo 안에서 바로 확인하고 `Enter`나 `Ctrl+C`로 복사할 수 있습니다.
- `settings.ini` 옆 `dictionaries` 폴더에 둔 오프라인 StarDict 사전(`.dict.dz` 포함)을 온라인 조회보다 먼저 검색합니다.
- 설정 > 검색에 "내장 확장 기능" 섹션과 "사전 및 빠른 번역" 스위치를 추가했으며(`gonavo enable/disable dictionary` 지원), 숨김 15초 후 캐시를 비웁니다.

### Español

Se añadió la extensión integrada en Rust puro «Diccionario y traducción» con búsqueda bidireccional, interruptor en Configuración > Búsqueda y soporte para diccionarios StarDict sin conexión (`.ifo`, `.idx`, `.dict`, `.dict.dz`) compatibles con GoldenDict, sin añadir un entorno pesado de plugins.

- Escribe `dict`, `td`, `tr`, `ev`, `ve`, `en` o `vi` seguido de una palabra o frase para ver la traducción, fonética IPA y categorías gramaticales en Gonavo; pulsa `Enter` o `Ctrl+C` para copiar.
- Lee diccionarios StarDict sin conexión ubicados en la carpeta `dictionaries` junto a `settings.ini` (incluidos archivos `.dict.dz`), dándoles prioridad frente a la consulta en línea.
- Se añadió la sección «Extensiones integradas» con el interruptor «Diccionario y traducción» en Configuración > Búsqueda (y `gonavo enable/disable dictionary`), limpiando la caché tras 15 segundos oculto.

### Français

Ajout d’une extension intégrée en Rust pur « Dictionnaire et traduction » prenant en charge la traduction bidirectionnelle, un interrupteur dans Paramètres > Recherche et les dictionnaires StarDict hors ligne (`.ifo`, `.idx`, `.dict`, `.dict.dz`) compatibles avec GoldenDict, sans moteur de plugins lourd.

- Tapez `dict`, `td`, `tr`, `ev`, `ve`, `en` ou `vi` suivi d’un mot ou d’une expression pour afficher la traduction, la phonétique IPA et les catégories grammaticales dans Gonavo ; `Entrée` ou `Ctrl+C` copie le résultat.
- Lit les dictionnaires StarDict hors ligne placés dans le dossier `dictionaries` à côté de `settings.ini` (y compris `.dict.dz`), en priorité avant toute requête réseau.
- Ajout de la section « Extensions intégrées » avec l’interrupteur « Dictionnaire et traduction » dans Paramètres > Recherche (et `gonavo enable/disable dictionary`), avec vidage du cache après 15 secondes masqué.

### Deutsch

Integrierte reine Rust-Erweiterung „Wörterbuch & Übersetzen“ für bidirektionales Nachschlagen hinzugefügt, inklusive Schalter unter Einstellungen > Suche und Unterstützung für Offline-StarDict-Wörterbücher (`.ifo`, `.idx`, `.dict`, `.dict.dz`, kompatibel mit GoldenDict) ohne schwere Plugin-Laufzeit.

- Tippe `dict`, `td`, `tr`, `ev`, `ve`, `en` oder `vi` gefolgt von einem Wort oder Satz, um Übersetzung, IPA-Lautschrift und Wortarten direkt in Gonavo anzuzeigen; `Enter` oder `Ctrl+C` kopiert das Ergebnis.
- Liest Offline-StarDict-Wörterbücher im Ordner `dictionaries` neben `settings.ini` (einschließlich `.dict.dz`) vorrangig vor Online-Abfragen.
- Abschnitt „Integrierte Erweiterungen“ mit Schalter „Wörterbuch & Übersetzen“ unter Einstellungen > Suche hinzugefügt (sowie `gonavo enable/disable dictionary`); der Cache wird nach 15 Sekunden im Hintergrund geleert.

## v0.2.49

### Tiếng Việt

Giảm lượng bộ nhớ GPU chia sẻ và bộ nhớ cam kết của trình khởi chạy khi ẩn nền, đồng thời tránh tạo sẵn hiệu ứng mờ `HostBackdropBrush` khi không sử dụng chế độ Kính thường.

- Tạo lười bề mặt vẽ chính (`CompositionDrawingSurface`) và chổi mờ `HostBackdropBrush` của `Scene`, chỉ cấp phát khi thực sự vẽ hoặc bật chế độ Kính thường.
- Khi trình khởi chạy ẩn quá 15 giây (`trim_idle_memory`), giải phóng thêm bề mặt vẽ chính, bộ đệm bút vẽ Direct2D (`PaintCache`) và các bitmap biểu tượng GPU trước khi gọi `ClearResources` và `IDXGIDevice3::Trim()`.

### English

Reduced shared GPU memory and committed memory held by the launcher while idle in the background, and avoided eagerly creating the `HostBackdropBrush` blur pipeline when Standard Glass is not active.

- Lazily created the main `CompositionDrawingSurface` and Standard Glass `HostBackdropBrush` in `Scene` only when drawing or when Standard Glass is enabled.
- Extended the 15-second idle trim (`trim_idle_memory`) to release the main drawing surface, Direct2D `PaintCache` resources and GPU icon bitmaps before calling `ClearResources` and `IDXGIDevice3::Trim()`.

### 简体中文

降低启动器在后台隐藏时的共享 GPU 内存与已提交内存占用，并在未启用标准玻璃模式时避免预先创建 `HostBackdropBrush` 模糊管线。

- 在 `Scene` 中按需延迟创建主绘制表面（`CompositionDrawingSurface`）和标准玻璃使用的 `HostBackdropBrush`。
- 扩展隐藏 15 秒后的空闲清理（`trim_idle_memory`），在调用 `ClearResources` 与 `IDXGIDevice3::Trim()` 前同步释放主绘制表面、Direct2D `PaintCache` 资源与 GPU 图标位图。

### 日本語

バックグラウンド待機時のランチャーによる共有 GPU メモリおよびコミット済みメモリの消費を削減し、スタンダードグラス未使用時の `HostBackdropBrush` 先行生成を省きました。

- `Scene` のメイン描画サーフェス（`CompositionDrawingSurface`）とスタンダードグラス用 `HostBackdropBrush` を、実際に描画または有効化した時点で遅延生成するようにしました。
- 15 秒間の非表示トリム（`trim_idle_memory`）で、`ClearResources` と `IDXGIDevice3::Trim()` の前にメイン描画サーフェス・Direct2D `PaintCache`・GPU アイコンビットマップも解放するようにしました。

### Русский

Снижено потребление общей видеопамяти GPU и выделенной памяти лаунчера в фоновом режиме, а также убрано преждевременное создание эффекта `HostBackdropBrush`, когда режим «Обычное стекло» не используется.

- Основная поверхность рисования (`CompositionDrawingSurface`) и кисть размытия `HostBackdropBrush` в `Scene` теперь создаются лениво только при отрисовке или включении «Обычного стекла».
- Очистка после 15 секунд простоя (`trim_idle_memory`) дополнительно освобождает основную поверхность, кэш Direct2D (`PaintCache`) и GPU-текстуры иконок перед вызовом `ClearResources` и `IDXGIDevice3::Trim()`.

### 한국어

백그라운드 대기 시 런처의 공유 GPU 메모리와 커밋 메모리 점유를 줄이고, 일반 글래스 모드가 비활성일 때 `HostBackdropBrush` 블러 파이프라인을 미리 만들지 않도록 개선했습니다.

- `Scene`의 기본 그리기 표면(`CompositionDrawingSurface`)과 일반 글래스용 `HostBackdropBrush`를 실제 그리기 또는 활성화 시점에 지연 생성하도록 변경했습니다.
- 15초 유휴 정리(`trim_idle_memory`)에서 `ClearResources`와 `IDXGIDevice3::Trim()` 호출 전에 기본 그리기 표면, Direct2D `PaintCache`, GPU 아이콘 비트맵까지 함께 해제하도록 확장했습니다.

### Español

Se redujo la memoria GPU compartida y la memoria confirmada del lanzador en reposo en segundo plano, y se evitó crear de forma anticipada el desenfoque `HostBackdropBrush` cuando el modo Vidrio estándar no está activo.

- La superficie principal (`CompositionDrawingSurface`) y el pincel `HostBackdropBrush` de `Scene` ahora se crean bajo demanda solo al dibujar o al activar Vidrio estándar.
- La limpieza tras 15 segundos oculto (`trim_idle_memory`) libera además la superficie principal, los recursos Direct2D de `PaintCache` y los mapas de bits GPU de iconos antes de llamar a `ClearResources` e `IDXGIDevice3::Trim()`.

### Français

Réduction de la mémoire GPU partagée et de la mémoire engagée du lanceur lorsqu’il est masqué en arrière-plan, sans créer inutilement l’effet `HostBackdropBrush` lorsque le mode Verre standard n’est pas actif.

- Création différée de la surface principale (`CompositionDrawingSurface`) et du pinceau `HostBackdropBrush` dans `Scene` uniquement lors du dessin ou de l’activation du Verre standard.
- Le nettoyage après 15 secondes d’inactivité (`trim_idle_memory`) libère désormais aussi la surface principale, le cache Direct2D (`PaintCache`) et les textures GPU d’icônes avant d’appeler `ClearResources` et `IDXGIDevice3::Trim()`.

### Deutsch

Reduziert den geteilten GPU-Speicher und den zugesicherten Arbeitsspeicher des Launchers im ausgeblendeten Leerlauf und vermeidet das vorzeitige Erstellen von `HostBackdropBrush`, wenn Standard-Glas nicht aktiv ist.

- Die Hauptzeichenfläche (`CompositionDrawingSurface`) und der `HostBackdropBrush` in `Scene` werden nun erst bei Bedarf beim Zeichnen oder Aktivieren von Standard-Glas erstellt.
- Die Bereinigung nach 15 Sekunden Leerlauf (`trim_idle_memory`) gibt zusätzlich die Hauptzeichenfläche, Direct2D-`PaintCache`-Ressourcen und GPU-Symbol-Bitmaps vor `ClearResources` und `IDXGIDevice3::Trim()` frei.

## v0.2.48

### Tiếng Việt

Tách riêng hạn mức tìm nội dung (`in:`) cho ghi chú và tài liệu Office (`.txt`, `.docx`, `.xlsx`, `.pptx`, `.rtf`) khỏi các tệp Markdown/CSV số lượng lớn, đồng thời quét các tệp văn bản thuần siêu nhanh trước khi giải nén tệp Office để tìm ra ngay cả những ghi chú cũ nhiều tháng mà không cần gõ đuôi tệp.

- Chia ứng viên `Catalog::content_slots` khi không lọc đuôi thành 3 nhóm: 50% cho ghi chú và Office, 25% cho Markdown/CSV, và 25% cho mã nguồn/cấu hình.
- Sắp xếp quét các tệp văn bản thuần trước tệp Office nén ZIP trong `prioritize_content_paths`, tránh để vài chục tệp Office dung lượng lớn ngốn hết ngân sách thời gian 2,5 giây trước khi kịp đọc các tệp `.txt` nhỏ.

### English

Separated personal notes and Office documents (`.txt`, `.docx`, `.xlsx`, `.pptx`, `.rtf`) from high-volume Markdown/CSV files in unfiltered content search (`in:`), and scanned fast plain-text files before decompressing Office archives so months-old notes show up without typing an extension filter.

- Split unfiltered `Catalog::content_slots` into three quotas: 50% notes and Office documents, 25% Markdown and tabular data, and 25% source code and configuration.
- Ordered plain-text candidates ahead of ZIP-compressed Office files in `prioritize_content_paths` so large Office archives do not exhaust the 2.5-second scan budget before small `.txt` files are read.

### 简体中文

在未指定扩展名的内容搜索（`in:`）中将个人笔记与 Office 文档（`.txt`、`.docx`、`.xlsx`、`.pptx`、`.rtf`）与大量 Markdown/CSV 文件分开配额，并优先扫描纯文本文件再解压 Office 压缩包，无需输入扩展名即可搜出数月前的笔记。

- 在无扩展名过滤时将 `Catalog::content_slots` 分为三类配额：50% 笔记与 Office 文档、25% Markdown/CSV、25% 代码与配置。
- 在 `prioritize_content_paths` 中将纯文本文件排在 ZIP 压缩的 Office 文件之前扫描，避免大型 Office 文档耗尽 2.5 秒预算而漏掉小型 `.txt` 文件。

### 日本語

拡張子なしのファイル内容検索（`in:`）で、メモと Office 文書（`.txt`・`.docx`・`.xlsx`・`.pptx`・`.rtf`）の枠を大量の Markdown/CSV から分離し、Office 圧縮ファイルの展開より先に高速なプレーンテキストを走査することで、拡張子を入力せず数か月前のメモも見つけられるようにしました。

- 拡張子フィルタなしの `Catalog::content_slots` をメモ・Office 50%、Markdown・CSV 25%、コード・設定 25% の 3 枠に分割しました。
- `prioritize_content_paths` で ZIP 圧縮の Office ファイルより先にプレーンテキストを走査するよう並べ替え、大きな Office ファイルが 2.5 秒の走査予算を使い切って小さな `.txt` を見落とすのを防ぎました。

### Русский

Квота личных заметок и документов Office (`.txt`, `.docx`, `.xlsx`, `.pptx`, `.rtf`) при поиске по содержимому (`in:`) без фильтра отделена от массивов Markdown/CSV, а быстрые текстовые файлы теперь просматриваются раньше распаковки архивов Office, чтобы находить заметки многомесячной давности без указания расширения.

- `Catalog::content_slots` без фильтра расширений распределяет квоту на три группы: 50% для заметок и Office, 25% для Markdown/CSV и 25% для кода и конфигураций.
- В `prioritize_content_paths` обычные текстовые файлы поставлены перед ZIP-архивами Office, чтобы крупные документы Office не расходовали весь бюджет 2,5 с до чтения небольших `.txt`.

### 한국어

확장자를 지정하지 않은 내용 검색(`in:`)에서 개인 메모 및 Office 문서(`.txt`, `.docx`, `.xlsx`, `.pptx`, `.rtf`) 할당량을 대량의 Markdown/CSV와 분리하고, Office 압축 파일 해제보다 빠른 일반 텍스트 파일을 먼저 스캔해 확장자 없이도 몇 달 전 메모를 바로 찾도록 개선했습니다.

- 확장자 필터가 없을 때 `Catalog::content_slots`를 메모·Office 50%, Markdown·CSV 25%, 코드·설정 25%의 3개 할당량으로 분리했습니다.
- `prioritize_content_paths`에서 ZIP 압축 Office 파일보다 일반 텍스트 파일을 먼저 배치해, 대용량 Office 문서가 2.5초 스캔 예산을 소진해 작은 `.txt`를 놓치는 일을 방지했습니다.

### Español

Se separó la cuota de notas personales y documentos Office (`.txt`, `.docx`, `.xlsx`, `.pptx`, `.rtf`) de los archivos Markdown/CSV numerosos en las búsquedas de contenido sin filtro (`in:`), y se escanean los archivos de texto plano antes de descomprimir Office para encontrar notas antiguas sin escribir la extensión.

- `Catalog::content_slots` divide ahora la cuota sin filtro en tres grupos: 50% para notas y Office, 25% para Markdown/CSV y 25% para código y configuración.
- `prioritize_content_paths` ordena los archivos de texto plano antes que los archivos Office comprimidos en ZIP para que documentos Office pesados no agoten el presupuesto de 2,5 s antes de leer `.txt` pequeños.

### Français

Séparation du quota des notes personnelles et documents Office (`.txt`, `.docx`, `.xlsx`, `.pptx`, `.rtf`) des fichiers Markdown/CSV nombreux lors des recherches dans le contenu (`in:`) sans filtre, avec analyse prioritaire des fichiers texte brut avant la décompression Office pour retrouver des notes anciennes sans préciser l’extension.

- `Catalog::content_slots` répartit désormais le quota sans filtre en trois parts : 50% pour les notes et Office, 25% pour Markdown/CSV et 25% pour le code et la configuration.
- `prioritize_content_paths` place les fichiers texte brut avant les archives ZIP Office afin que les gros documents Office n’épuisent pas le budget de 2,5 s avant la lecture des petits `.txt`.

### Deutsch

Für ungefilterte Inhaltssuchen (`in:`) wurden persönliche Notizen und Office-Dokumente (`.txt`, `.docx`, `.xlsx`, `.pptx`, `.rtf`) von umfangreichen Markdown/CSV-Beständen getrennt, und reine Textdateien werden nun vor dem Entpacken von Office-Archiven durchsucht, damit auch Monate alte Notizen ohne Endungsfilter erscheinen.

- `Catalog::content_slots` teilt das Kontingent ohne Erweiterungsfilter nun dreifach auf: 50% für Notizen und Office, 25% für Markdown/CSV und 25% für Code und Konfiguration.
- `prioritize_content_paths` prüft reine Textdateien vor ZIP-komprimierten Office-Dateien, damit große Office-Archive das 2,5-Sekunden-Budget nicht aufbrauchen, bevor kleine `.txt`-Dateien gelesen werden.

## v0.2.47

### Tiếng Việt

Dành riêng hạn mức ưu tiên cho tài liệu và ghi chú khi tìm nội dung trong tệp (`in:`) không chỉ định đuôi, giúp các tệp `.txt`, `.md`, `.docx`, `.xlsx`, `.pptx` sửa từ nhiều tháng trước không bị hàng nghìn tệp mã nguồn mới hơn đẩy khỏi phạm vi quét.

- Tách hạn mức chọn ứng viên trong `Catalog::content_slots` (3/4 cho nhóm tài liệu/ghi chú, 1/4 cho mã nguồn và cấu hình) khi truy vấn `in:` không kèm bộ lọc đuôi tệp, đồng thời nâng tổng giới hạn ứng viên toàn máy lên 6.144 tệp.

### English

Reserved a dedicated candidate quota for documents and notes during unfiltered in-file content searches (`in:`) so older `.txt`, `.md`, `.docx`, `.xlsx` and `.pptx` files are not crowded out by thousands of recently modified source files.

- Split `Catalog::content_slots` into a 3/4 document-and-notes quota and a 1/4 code-and-config quota when no extension filter is specified, and raised the global candidate limit to 6,144 files.

### 简体中文

在未指定扩展名的文件内容搜索（`in:`）中为文档与笔记预留专属配额，避免数月前修改的 `.txt`、`.md`、`.docx`、`.xlsx`、`.pptx` 文件被大量近期代码文件挤出扫描范围。

- 当 `in:` 查询未带扩展名过滤时，在 `Catalog::content_slots` 中将候选配额按 3/4 分配给文档与笔记、1/4 分配给代码与配置文件，并将全局候选上限提升至 6,144。

### 日本語

拡張子を指定しないファイル内容検索（`in:`）で文書・メモ専用の候補枠を確保し、数か月前に更新した `.txt`・`.md`・`.docx`・`.xlsx`・`.pptx` が大量のソースコードに押し出されないようにしました。

- 拡張子フィルタなしの `in:` 検索において `Catalog::content_slots` の候補枠を文書・メモ 3/4、コード・設定 1/4 に分離し、全体の候補上限を 6,144 ファイルへ引き上げました。

### Русский

Выделена отдельная квота кандидатов для документов и заметок при поиске по содержимому (`in:`) без фильтра расширений, чтобы более старые файлы `.txt`, `.md`, `.docx`, `.xlsx` и `.pptx` не вытеснялись тысячами свежих файлов исходного кода.

- Квота `Catalog::content_slots` без фильтра расширений разделена в пропорции 3/4 для документов и заметок и 1/4 для кода и конфигураций, а общий лимит кандидатов увеличен до 6 144 файлов.

### 한국어

확장자를 지정하지 않은 파일 내용 검색(`in:`)에서 문서 및 메모 전용 후보 할당량을 확보해, 몇 달 전 수정한 `.txt`, `.md`, `.docx`, `.xlsx`, `.pptx` 파일이 수많은 최신 코드 파일에 밀려 누락되지 않도록 개선했습니다.

- 확장자 필터가 없는 `in:` 검색 시 `Catalog::content_slots`의 후보 한도를 문서·메모 3/4, 코드·설정 1/4로 분리하고 전체 후보 한도를 6,144개로 확대했습니다.

### Español

Se reservó una cuota dedicada para documentos y notas en las búsquedas de contenido (`in:`) sin filtro de extensión, evitando que archivos `.txt`, `.md`, `.docx`, `.xlsx` y `.pptx` más antiguos queden desplazados por miles de archivos de código recientes.

- `Catalog::content_slots` divide ahora la cuota en 3/4 para documentos y notas y 1/4 para código y configuración cuando no se especifica extensión, y eleva el límite global de candidatos a 6.144 archivos.

### Français

Réservation d’un quota dédié aux documents et notes lors des recherches dans le contenu (`in:`) sans filtre d’extension afin que les fichiers `.txt`, `.md`, `.docx`, `.xlsx` et `.pptx` plus anciens ne soient plus évincés par des milliers de fichiers de code récents.

- `Catalog::content_slots` répartit désormais les candidats à hauteur de 3/4 pour les documents et notes et 1/4 pour le code et la configuration en l’absence de filtre d’extension, tout en portant la limite globale à 6 144 fichiers.

### Deutsch

Für ungefilterte Volltextsuchen (`in:`) wurde ein eigenes Kontingent für Dokumente und Notizen reserviert, damit ältere `.txt`-, `.md`-, `.docx`-, `.xlsx`- und `.pptx`-Dateien nicht von tausenden neueren Quellcodedateien verdrängt werden.

- `Catalog::content_slots` teilt das Kandidatenlimit ohne Erweiterungsfilter nun im Verhältnis 3/4 für Dokumente und Notizen zu 1/4 für Code und Konfiguration auf und hebt das Gesamtlimit auf 6.144 Dateien an.

## v0.2.46

### Tiếng Việt

Sửa lỗi chữ bị cắt đứt ngang khi di chuột hoặc chuyển dòng trong danh sách kết quả đã cuộn xuống.

- Mở rộng vùng vẽ lại `contentBounds` của lớp làm mờ mép trên (`PushLayer`) theo đúng phạm vi pixel đã xóa của `BeginDraw` cộng lề an toàn, tránh để lại vệt xóa 1 đến 2 pixel cắt ngang qua chữ của dòng lân cận.
- Bỏ qua bước tạo lớp `PushLayer` khi vùng vẽ lại của thanh chọn nằm hoàn toàn bên dưới dải mờ mép trên, vừa loại bỏ lỗi rạch chữ vừa giảm thêm tải vẽ khi di chuột ở danh sách đã cuộn.

### English

Fixed horizontal slicing artifacts across result text when hovering or moving the selection in a scrolled results list.

- Derived the dirty-region `PushLayer` content bounds from the actual cleared surface rectangle plus a safety margin so partial redraws never leave an unpainted 1 to 2 pixel strip across neighboring rows.
- Skipped pushing the top-edge fade layer when the selection's dirty region lies entirely below the top fade band, avoiding unnecessary offscreen layer passes while scrolling or hovering.

### 简体中文

修复在已滚动的搜索结果列表中移动鼠标或切换选中项时文字出现横向断层的问题。

- 根据 `BeginDraw` 实际清除的像素矩形加上安全边距来计算顶部渐隐层（`PushLayer`）的 `contentBounds`，避免局部重绘在相邻行文字上留下 1 到 2 像素未重绘的空白条纹。
- 当选中高亮的脏矩形完全位于顶部渐隐带下方时跳过 `PushLayer`，在消除断层的同时进一步降低滚动后悬停的绘制开销。

### 日本語

スクロールした検索結果リストでホバーや選択移動を行った際に文字が水平方向に途切れる表示崩れを修正しました。

- 上端フェード用 `PushLayer` の `contentBounds` を `BeginDraw` で実際にクリアしたサーフェス矩形と安全マージンから算出するようにし、隣接行の文字に 1 から 2 ピクセルの未描画帯が残らないようにしました。
- 選択ハイライトのダーティ領域が上端フェード帯より下に完全に収まる場合は `PushLayer` を省略し、スクロール後のホバー描画負荷もさらに低減しました。

### Русский

Исправлено горизонтальное разрезание текста строк при наведении курсора или перемещении выделения в прокрученном списке результатов.

- Границы `contentBounds` слоя верхнего затухания (`PushLayer`) теперь вычисляются из фактически очищенного прямоугольника поверхности `BeginDraw` с запасом, чтобы частичная перерисовка не оставляла незакрашенную полосу в 1-2 пикселя поверх соседних строк.
- Создание слоя `PushLayer` пропускается, когда обновляемая область выделения полностью находится ниже верхней зоны затухания, что дополнительно снижает нагрузку при наведении.

### 한국어

스크롤된 검색 결과 목록에서 마우스를 올리거나 선택을 이동할 때 글자가 가로로 잘려 보이던 렌더링 오류를 수정했습니다.

- 상단 페이드 레이어(`PushLayer`)의 `contentBounds`를 `BeginDraw`로 실제 지워진 표면 사각형과 여유 폭 기준으로 계산해, 부분 다시 그리기 시 인접 행 글자에 1~2픽셀 빈 줄이 남지 않도록 했습니다.
- 선택 하이라이트의 더티 영역이 상단 페이드 구간 아래에 완전히 놓일 때는 `PushLayer`를 생략해 불필요한 오프스크린 레이어 비용도 줄였습니다.

### Español

Se corrigieron los cortes horizontales en el texto de los resultados al mover el cursor o cambiar la selección en una lista desplazada.

- Los límites `contentBounds` de la capa de desvanecimiento superior (`PushLayer`) ahora se calculan a partir del rectángulo realmente borrado en `BeginDraw` más un margen de seguridad, evitando franjas sin repintar de 1 a 2 píxeles sobre filas vecinas.
- Se omite `PushLayer` cuando la región sucia de la selección queda completamente por debajo de la banda superior de desvanecimiento, reduciendo además el coste de dibujo al mover el cursor.

### Français

Correction des coupures horizontales sur le texte des résultats lors du survol ou du déplacement de la sélection dans une liste déjà défilée.

- Les limites `contentBounds` de la couche de fondu supérieur (`PushLayer`) sont désormais calculées à partir du rectangle réellement effacé par `BeginDraw` avec une marge de sécurité, évitant toute bande non redessinée de 1 à 2 pixels sur les lignes voisines.
- L’application de `PushLayer` est ignorée lorsque la zone sale de la sélection se trouve entièrement sous la bande de fondu supérieure, réduisant encore la charge graphique au survol.

### Deutsch

Behebt horizontale Schnittartefakte im Text der Suchergebnisse beim Überfahren oder Wechseln der Auswahl in einer gescrollten Ergebnisliste.

- Die `contentBounds` des oberen Ausblende-Layers (`PushLayer`) werden nun aus dem tatsächlich durch `BeginDraw` gelöschten Oberflächenrechteck zuzüglich Sicherheitsrand berechnet, sodass beim partiellen Neuzeichnen kein 1 bis 2 Pixel breiter Streifen in Nachbarzeilen leer bleibt.
- `PushLayer` wird übersprungen, wenn der neu zu zeichnende Auswahlbereich vollständig unterhalb des oberen Ausblendebands liegt, was zusätzlich die Zeichenlast beim Überfahren senkt.

## v0.2.45

### Tiếng Việt

Sửa lỗi tìm nội dung trong tệp (`in:`) bỏ sót các tệp mới chỉnh sửa trên giao diện, tăng tốc quét nội dung bằng đa luồng, và hiển thị rõ thông báo trạng thái dịch vụ khi dịch vụ tìm tệp chưa chạy.

- Đổi cách chọn ứng viên cho tìm nội dung trong `Catalog::content_slots` sang ưu tiên các tệp mới sửa gần đây nhất (và các tệp mới tạo đang chờ cập nhật siêu dữ liệu) thay vì chỉ lấy các bản ghi đầu tiên theo thứ tự MFT, nâng giới hạn ứng viên toàn máy từ 320 lên 4.096 và giữ nguyên thứ tự mới nhất trong từng nhóm ưu tiên.
- Quét nội dung tệp song song tối đa 4 luồng theo đúng thứ tự ưu tiên ban đầu và nâng giới hạn quét theo thư mục (`--in`) lên 4.096 tệp.
- Sửa lỗi gợi ý "Tìm nội dung trong tệp" che mất thông báo dịch vụ chưa chạy khi người dùng tìm tệp mà dịch vụ Gonavo đang tắt hoặc bản Portable chưa có quyền quản trị.

### English

Fixed in-file content search (`in:`) missing recently edited files in the launcher, sped up content scanning with parallel workers, and restored the service-unavailable notice when the indexing service is not running.

- Changed `Catalog::content_slots` to select the most recently modified files (and freshly created files with pending metadata) instead of the earliest MFT records, raised the global candidate limit from 320 to 4,096 with per-drive response budgets, and preserved recency ordering within each path priority tier.
- Parallelized content scanning across up to 4 worker threads while preserving candidate priority order, and raised the scoped folder (`--in`) content limit from 400 to 4,096 files.
- Prevented the "Search inside files" fallback action from hiding the service-unavailable message when the Gonavo indexing service is stopped or the Portable build is running without administrator rights.

### 简体中文

修复界面中的文件内容搜索（`in:`）遗漏近期修改文件的问题，通过多线程加快内容扫描速度，并在索引服务未运行时正确显示服务状态提示。

- 调整 `Catalog::content_slots` 优先选取最近修改的文件（以及元数据待同步的新建文件）而非最早的 MFT 记录，将全局候选上限从 320 提高到 4,096 并按磁盘均分响应预算，同时在各路径优先级分组内保留最新修改顺序。
- 使用最多 4 个工作线程并行扫描文件内容并保持原有优先级顺序，同时将目录范围搜索（`--in`）的文件上限从 400 提高到 4,096。
- 修复在索引服务未启动或便携版未以管理员身份运行时，“在文件内容中搜索”提示项遮挡服务不可用提示的问题。

### 日本語

ランチャーでのファイル内容検索（`in:`）が最近編集したファイルを見落とす不具合を修正し、並列スキャンによる高速化と、インデックスサービス停止時の案内表示を修正しました。

- `Catalog::content_slots` が古い MFT 順ではなく最近更新されたファイル（およびメタデータ未同期の新規ファイル）を優先して選ぶように変更し、全体候補の上限を 320 から 4,096 に引き上げ、各パス優先度グループ内の新しい順を維持しました。
- ファイル内容のスキャンを最大 4 スレッドで並列化しつつ優先順位を保持し、フォルダ指定（`--in`）の上限を 400 から 4,096 ファイルに拡大しました。
- インデックスサービスが停止中、またはポータブル版を標準権限で起動している場合に、「ファイル内容から検索」の候補がサービス停止メッセージを上書きして隠してしまう不具合を修正しました。

### Русский

Исправлен пропуск недавно изменённых файлов при поиске по содержимому (`in:`) в лаунчере, ускорено сканирование за счёт многопоточности и восстановлено отображение уведомления об остановленной службе индексации.

- `Catalog::content_slots` теперь выбирает самые недавно изменённые файлы (и только что созданные файлы с ожидающими метаданными) вместо первых записей MFT; общий лимит кандидатов увеличен с 320 до 4 096 с распределением бюджета по дискам и сохранением порядка новизны внутри групп приоритета.
- Сканирование содержимого распараллелено до 4 потоков с сохранением исходного порядка приоритета, а лимит поиска в выбранной папке (`--in`) увеличен с 400 до 4 096 файлов.
- Пункт «Искать внутри файлов» больше не перекрывает сообщение о неработающей службе Gonavo, когда служба остановлена или портативная версия запущена без прав администратора.

### 한국어

런처의 파일 내용 검색(`in:`)에서 최근 수정한 파일이 누락되는 문제를 수정하고, 멀티스레드 스캔으로 속도를 높였으며, 색인 서비스가 실행 중이지 않을 때 안내 메시지가 정상 표시되도록 고쳤습니다.

- `Catalog::content_slots`가 오래된 MFT 순서 대신 최근 수정된 파일(및 메타데이터 동기화 대기 중인 새 파일)을 우선 선택하도록 변경하고, 전체 후보 한도를 320개에서 4,096개로 늘리며 각 경로 우선순위 구간 내 최신 순서를 유지했습니다.
- 기존 우선순위 순서를 유지하면서 최대 4개 스레드로 파일 내용을 병렬 스캔하도록 개선하고, 폴더 범위 검색(`--in`) 한도를 400개에서 4,096개 파일로 확대했습니다.
- Gonavo 색인 서비스가 중지되었거나 포터블 버전을 일반 권한으로 실행한 상태에서 "파일 내용에서 검색" 제안 항목이 서비스 미실행 안내를 가리는 문제를 수정했습니다.

### Español

Se corrigió la omisión de archivos modificados recientemente en la búsqueda dentro de archivos (`in:`), se aceleró el escaneo con hilos en paralelo y se restauró el aviso cuando el servicio de indexación no está en ejecución.

- `Catalog::content_slots` ahora selecciona los archivos modificados más recientemente (y los recién creados con metadatos pendientes) en lugar de los primeros registros MFT, eleva el límite global de candidatos de 320 a 4.096 con presupuesto repartido por unidad y conserva el orden por fecha dentro de cada nivel de prioridad.
- El escaneo de contenido ahora usa hasta 4 hilos en paralelo manteniendo el orden de prioridad original, y el límite en búsquedas acotadas por carpeta (`--in`) sube de 400 a 4.096 archivos.
- La sugerencia «Buscar dentro de archivos» ya no oculta el mensaje de servicio detenido cuando el servicio Gonavo no se está ejecutando o la versión portátil corre sin permisos de administrador.

### Français

Correction de l’oubli des fichiers récemment modifiés lors de la recherche dans le contenu (`in:`), accélération de l’analyse par parallélisation et rétablissement du message d’état lorsque le service d’indexation est arrêté.

- `Catalog::content_slots` sélectionne désormais les fichiers modifiés le plus récemment (ainsi que les fichiers nouvellement créés aux métadonnées en attente) au lieu des premiers enregistrements MFT, porte la limite globale de candidats de 320 à 4 096 avec un budget réparti par lecteur et conserve l’ordre de fraîcheur dans chaque niveau de priorité.
- L’analyse du contenu est parallélisée sur jusqu’à 4 threads tout en préservant l’ordre de priorité initial, et la limite des recherches limitées à un dossier (`--in`) passe de 400 à 4 096 fichiers.
- L’action « Rechercher dans les fichiers » ne masque plus le message indiquant que le service Gonavo est arrêté lorsque le service ne tourne pas ou que l’édition portable est lancée sans droits administrateur.

### Deutsch

Behebt das Übersehen kürzlich geänderter Dateien bei der Volltextsuche (`in:`), beschleunigt das Einlesen durch Parallelisierung und zeigt den Hinweis zum gestoppten Indexdienst wieder zuverlässig an.

- `Catalog::content_slots` wählt nun die zuletzt geänderten Dateien (sowie neu erstellte Dateien mit ausstehenden Metadaten) statt der frühesten MFT-Einträge, erhöht das globale Kandidatenlimit von 320 auf 4.096 mit pro Laufwerk aufgeteiltem Budget und behält die Aktualitätsreihenfolge je Prioritätsstufe bei.
- Die Inhaltssuche arbeitet nun parallel mit bis zu 4 Threads unter Beibehaltung der ursprünglichen Prioritätsreihenfolge, und das Limit für Ordner-gefilterte Suchen (`--in`) steigt von 400 auf 4.096 Dateien.
- Der Vorschlag „In Dateien suchen“ überdeckt nicht mehr die Meldung zum gestoppten Gonavo-Dienst, wenn der Dienst nicht läuft oder die Portable-Version ohne Administratorrechte gestartet wurde.

## v0.2.44

### Tiếng Việt

Chuyển bộ đệm hình học và bút vẽ Direct2D của biểu tượng vào vòng đời sở hữu của chính cửa sổ trình khởi chạy thay vì `thread_local!`, tránh nguy cơ kẹt khóa nạp thư viện Windows khi luồng thoát trong khi vẫn giữ trọn mức giảm CPU giao diện.

- Gắn bộ đệm `symbols::Cache` trực tiếp vào `PaintCache` của cửa sổ trình khởi chạy để giải phóng tường minh trên luồng giao diện khi khôi phục thiết bị hoặc đóng cửa sổ.

### English

Moved the Direct2D symbol geometry and brush cache from `thread_local!` storage into the launcher window's own `PaintCache`, eliminating Windows loader-lock deadlock risk on thread teardown while preserving the full UI CPU savings.

- Owned `symbols::Cache` directly inside `PaintCache` so Direct2D resources are released explicitly on the UI thread during device recovery and window destruction.

### 简体中文

将 Direct2D 符号几何与画刷缓存从 `thread_local!` 移入启动器窗口自有的 `PaintCache` 中管理，避免线程退出时触发 Windows 加载器锁死锁，同时保持完整的界面 CPU 优化收益。

- 由窗口的 `PaintCache` 直接持有 `symbols::Cache`，在设备恢复或窗口销毁时于界面线程上显式释放 Direct2D 资源。

### 日本語

Direct2D シンボルのジオメトリとブラシのキャッシュを `thread_local!` からランチャーウィンドウ所有の `PaintCache` へ移し、UI の CPU 削減効果を維持したままスレッド終了時の Windows ローダーロックによるデッドロックを防ぎました。

- `symbols::Cache` をウィンドウの `PaintCache` で直接所有し、デバイス復旧やウィンドウ破棄時に UI スレッド上で明示的に解放するようにしました。

### Русский

Кэш геометрий и кистей Direct2D для векторных значков перенесён из `thread_local!` во владение `PaintCache` окна лаунчера, что устраняет риск взаимоблокировки загрузчика Windows при завершении потоков при сохранении всего выигрыша по CPU.

- `symbols::Cache` теперь хранится напрямую в `PaintCache` окна и явно освобождается в потоке интерфейса при восстановлении устройства или закрытии окна.

### 한국어

Direct2D 기호 지오메트리 및 브러시 캐시를 `thread_local!`에서 런처 창이 직접 소유하는 `PaintCache`로 옮겨, UI CPU 절감 효과를 유지하면서 스레드 종료 시 Windows 로더 락 교착 위험을 없앴습니다.

- `symbols::Cache`를 창의 `PaintCache` 내부에서 직접 소유해 장치 복구와 창 종료 시 UI 스레드에서 명시적으로 해제하도록 변경했습니다.

### Español

Se movió la caché de geometrías y pinceles Direct2D de los símbolos desde `thread_local!` al `PaintCache` propio de la ventana del lanzador, eliminando el riesgo de interbloqueo del cargador de Windows al cerrar hilos y manteniendo todo el ahorro de CPU.

- `symbols::Cache` pasa a pertenecer directamente a `PaintCache` para liberar los recursos Direct2D de forma explícita en el hilo de interfaz durante la recuperación del dispositivo y al cerrar la ventana.

### Français

Déplacement du cache Direct2D des géométries et pinceaux de symboles depuis `thread_local!` vers le `PaintCache` de la fenêtre du lanceur, supprimant tout risque de blocage sur le verrou du chargeur Windows à la fin d’un thread tout en conservant le gain CPU.

- `symbols::Cache` est désormais détenu directement par `PaintCache` afin de libérer explicitement les ressources Direct2D sur le thread d’interface lors de la reprise du périphérique ou de la fermeture de la fenêtre.

### Deutsch

Der Direct2D-Cache für Symbolgeometrien und Pinsel wurde aus `thread_local!` in den fenstereigenen `PaintCache` des Launchers verlagert, wodurch das Risiko einer Windows-Loader-Lock-Verklemmung beim Thread-Ende beseitigt wird und die volle CPU-Ersparnis erhalten bleibt.

- `symbols::Cache` gehört nun direkt zu `PaintCache`, sodass Direct2D-Ressourcen bei der Gerätewiederherstellung und beim Schließen des Fensters explizit im UI-Thread freigegeben werden.

## v0.2.43

### Tiếng Việt

Giảm mạnh mức tiêu thụ CPU và RAM của giao diện trình khởi chạy khi mở cửa sổ, gõ tìm kiếm, di chuột hay cuộn danh sách, đồng thời khôi phục hoàn toàn tính năng kéo thả tệp và thư mục từ kết quả tìm kiếm sang ứng dụng khác.

- Sửa lỗi mất khả năng kéo thả tệp và nhấp chuột vào kết quả: khi nhấn giữ dòng kết quả, lời gọi `SetCapture` bị lặp lại khiến Windows phát `WM_CAPTURECHANGED` và hủy ngay trạng thái kéo thả trước khi người dùng kịp di chuyển chuột.
- Thêm cơ chế vẽ lại theo vùng bẩn (dirty-rect) cho thanh nháy con trỏ, nút cài đặt và dải chọn danh sách, giúp giảm CPU khi cửa sổ mở tĩnh xuống gần 0% và cắt hơn 75% CPU khi di chuột hoặc cuộn ở tần số quét 144 Hz.
- Đệm toàn bộ hình học biểu tượng vector, bút vẽ Direct2D, bố cục chữ DirectWrite tĩnh và động, khóa biểu tượng từng dòng, trạng thái IME và bề mặt kính lỏng khi ẩn/mở lại nhanh, giảm đáng kể tải CPU khi gõ lẫn lượng RAM sử dụng.

### English

Sharply reduced launcher UI CPU and memory usage across opening, typing, hovering and scrolling while fully restoring drag-and-drop for files and folders from search results.

- Fixed broken file drag-and-drop and row clicks caused by a redundant `SetCapture` call on mouse-down that triggered `WM_CAPTURECHANGED` synchronously and immediately cleared the pending drag state.
- Added partial dirty-rect surface updates for caret blinking, the settings button and row highlight/scroll animations, dropping static-open CPU to near 0% and cutting hover and scroll CPU by over 75% at 144 Hz.
- Cached vector symbol geometries and tile brushes, Direct2D brushes, static and dynamic DirectWrite text layouts, per-row icon keys, IME positioning and Liquid Glass surfaces/DIBs across quick reopen cycles, cutting typing CPU and launcher RAM usage substantially.

### 简体中文

大幅降低启动器界面在打开窗口、输入搜索、悬停和滚动时的 CPU 与内存占用，同时完整修复从搜索结果拖放文件与文件夹到其他应用的功能。

- 修复点击文件结果时因重复调用 `SetCapture` 同步触发 `WM_CAPTURECHANGED` 导致挂起拖拽状态被立即清除的问题，恢复正常的文件拖放与单击打开。
- 为光标闪烁、设置按钮与列表高亮及滚动动画引入局部脏矩形重绘，静态打开时 CPU 占用降至接近 0%，144 Hz 下悬停与滚动的 CPU 占用降低超过 75%。
- 缓存矢量图标几何与画刷、Direct2D 画刷、静态与动态 DirectWrite 文本布局、行图标键、IME 位置以及快速重开时的液态玻璃纹理与截图缓冲区，显著降低输入时的 CPU 消耗和内存占用。

### 日本語

ランチャー画面の起動・入力・ホバー・スクロール時の CPU とメモリ使用量を大幅に削減し、検索結果からのファイルおよびフォルダのドラッグ＆ドロップ機能を完全に復旧しました。

- マウス押下時の重複した `SetCapture` 呼び出しが同期的に `WM_CAPTURECHANGED` を発生させてドラッグ待機状態を即座に解除していた不具合を修正し、ファイルやフォルダのドラッグ＆ドロップとクリック起動を復旧しました。
- キャレット点滅、設定ボタン、選択ハイライトおよびスクロール描画に部分的なダーティ矩形更新を導入し、静止表示時の CPU 使用率をほぼ 0% に、144 Hz でのホバーおよびスクロール時の CPU 負荷を 75% 以上削減しました。
- ベクター記号ジオメトリとブラシ、Direct2D ブラシ、静的および動的な DirectWrite テキストレイアウト、行アイコンキー、IME 位置更新、素早い再表示時のリキッドグラス用サーフェスと DIB をキャッシュし、入力時の CPU 負荷とメモリ消費を大きく低減しました。

### Русский

Значительно снижено потребление CPU и памяти интерфейсом лаунчера при открытии, вводе, наведении и прокрутке, а также полностью восстановлено перетаскивание файлов и папок из результатов поиска.

- Исправлена ошибка с неработающим перетаскиванием и кликом по файлам: повторный вызов `SetCapture` при нажатии кнопки мыши синхронно вызывал `WM_CAPTURECHANGED` и мгновенно сбрасывал ожидающее перетаскивание.
- Добавлена частичная перерисовка изменённых областей для мигания курсора, кнопки настроек, подсветки выбора и прокрутки: нагрузка CPU в статичном открытом состоянии снизилась почти до 0%, а при наведении и прокрутке на 144 Гц более чем на 75%.
- Кэшированы векторные геометрии и кисти значков, кисти Direct2D, статические и динамические макеты текста DirectWrite, ключи иконок, позиционирование IME, а также буферы «Жидкого стекла» между быстрыми открытиями, что заметно снизило нагрузку CPU при вводе и расход ОЗУ.

### 한국어

런처 창 열기, 입력, 마우스 올리기, 스크롤 시의 UI CPU 및 메모리 사용량을 대폭 줄이고, 검색 결과에서 파일과 폴더를 드래그 앤 드롭하는 기능을 완전히 복구했습니다.

- 마우스 누름 시 중복 호출되던 `SetCapture`가 `WM_CAPTURECHANGED`를 동기 발생시켜 대기 중인 드래그 상태를 즉시 취소하던 문제를 수정해 파일 및 폴더 드래그 앤 드롭과 클릭 실행을 복구했습니다.
- 커서 깜빡임, 설정 버튼, 선택 하이라이트 및 스크롤 애니메이션에 부분 더티 영역 다시 그리기를 적용해 정지 상태 CPU 사용량을 거의 0%로 낮추고 144 Hz 호버 및 스크롤 CPU 부하를 75% 이상 절감했습니다.
- 벡터 기호 지오메트리와 브러시, Direct2D 브러시, 정적 및 동적 DirectWrite 텍스트 레이아웃, 행 아이콘 키, IME 위치 갱신 및 빠른 재실행용 리퀴드 글래스 표면과 DIB를 캐시해 입력 시 CPU와 메모리 사용량을 크게 줄였습니다.

### Español

Se redujo drásticamente el uso de CPU y memoria de la interfaz del lanzador al abrir, escribir, pasar el cursor y desplazarse, además de restaurar por completo el arrastrar y soltar de archivos y carpetas desde los resultados.

- Se corrigió el fallo que impedía arrastrar y hacer clic en archivos debido a una llamada redundante a `SetCapture` al pulsar el ratón, la cual disparaba `WM_CAPTURECHANGED` de forma síncrona y cancelaba al instante el arrastre pendiente.
- Se añadió redibujado parcial por región sucia para el parpadeo del cursor, el botón de ajustes, el resaltado de filas y el desplazamiento, bajando el uso de CPU en reposo abierto a casi 0% y reduciendo en más de un 75% la CPU al mover el cursor o desplazarse a 144 Hz.
- Se almacenaron en caché geometrías y pinceles de símbolos vectoriales, pinceles Direct2D, diseños de texto DirectWrite estáticos y dinámicos, claves de iconos, posicionamiento IME y superficies de Vidrio líquido entre reaperturas rápidas, reduciendo notablemente la CPU al escribir y el consumo de RAM.

### Français

Réduction importante de l’utilisation CPU et mémoire de l’interface du lanceur à l’ouverture, à la frappe, au survol et au défilement, tout en restaurant entièrement le glisser-déposer de fichiers et dossiers depuis les résultats.

- Correction du blocage du glisser-déposer et du clic sur les fichiers causé par un appel redondant à `SetCapture` au clic, déclenchant `WM_CAPTURECHANGED` de manière synchrone et annulant immédiatement l’état de glisser en attente.
- Ajout du redessin partiel par zone sale pour le clignotement du curseur, le bouton des paramètres, la surbrillance de sélection et le défilement, ramenant le CPU fenêtre ouverte immobile près de 0% et réduisant de plus de 75% la charge CPU au survol et au défilement à 144 Hz.
- Mise en cache des géométries et pinceaux de symboles vectoriels, des pinceaux Direct2D, des mises en page DirectWrite statiques et dynamiques, des clés d’icônes, du positionnement IME ainsi que des surfaces et tampons Verre liquide lors des réouvertures rapides, diminuant nettement la charge CPU à la saisie et la RAM consommée.

### Deutsch

CPU- und Speicherverbrauch der Launcher-Oberfläche beim Öffnen, Tippen, Überfahren und Scrollen wurden drastisch gesenkt, und das Ziehen und Ablegen von Dateien und Ordnern aus den Suchergebnissen wurde vollständig wiederhergestellt.

- Fehler beim Drag-and-Drop und Anklicken von Dateien behoben: Ein doppelter `SetCapture`-Aufruf beim Maustastendruck löste synchron `WM_CAPTURECHANGED` aus und brach den anstehenden Ziehvorgang sofort ab.
- Partielles Neuzeichnen geänderter Bereiche (Dirty-Rects) für Cursor-Blinken, Einstellungsbutton, Auswahlhervorhebung und Scrollen eingeführt, wodurch die CPU-Last im offenen Ruhezustand auf nahezu 0% sinkt und beim Überfahren sowie Scrollen bei 144 Hz um über 75% reduziert wird.
- Vektorsymbol-Geometrien und Pinsel, Direct2D-Pinsel, statische und dynamische DirectWrite-Textlayouts, Zeilensymbol-Schlüssel, IME-Positionierung sowie Flüssigglas-Oberflächen und DIBs beim schnellen Wiederöffnen zwischengespeichert, was CPU-Last beim Tippen und RAM-Bedarf deutlich senkt.

## v0.2.42

### Tiếng Việt

Tối ưu sâu thuật toán tìm kiếm, luồng xử lý song song và lời gọi hệ thống trong cả dịch vụ chỉ mục lẫn trình khởi chạy, giúp tốc độ tìm kiếm, tìm gần đúng, dựng chỉ mục và phản hồi từng phím nhanh hơn nhiều lần trong khi vẫn giữ nguyên mức tiêu thụ RAM thấp.

- Thêm mặt nạ ký tự theo từng khối 64 mục (chỉ 0,125 byte/mục), kết hợp cắt tỉa ngưỡng điểm chia sẻ, chặn trên toán học chặt và quy hoạch động cửa sổ hẹp cho thuật toán tìm gần đúng: độ trễ tìm kiếm p50 trên 1 triệu tệp giảm hơn 14 lần và tìm gần đúng p50 giảm hơn 12 lần.
- Thay thế việc tạo luồng mới mỗi truy vấn bằng cụm luồng chờ tái sử dụng cho quét chỉ mục, tính dung lượng thư mục và tìm song song nhiều ổ đĩa; song song hóa bước sắp xếp dựng lại chỉ mục (nhanh hơn 1,4 đến 1,6 lần) và gộp một lượt quét tổng hợp khối.
- Loại bỏ tới 40 lời gọi hệ thống kiểm tra ổ đĩa mỗi lần gõ phím trong trình khởi chạy bằng cách truyền sẵn cờ thư mục từ dịch vụ, đồng thời chuyển xếp hạng lịch sử đã học sang tra cứu O(1) theo truy vấn, đệm danh sách ổ đĩa cố định và dùng hàm băm nhanh cho bộ đệm kiểm tra quyền truy cập.

### English

Deeply optimized search algorithms, worker concurrency and system calls across both the indexing service and the launcher, delivering multi-fold speedups for indexing, search, fuzzy fallback and per-keystroke responsiveness while keeping memory footprint unchanged.

- Added 64-row block character bitmasks (0.125 bytes/item) alongside shared-floor pruning, tighter fuzzy upper bounds and tight-window dynamic programming, cutting 1M-item search p50 latency by over 14x and fuzzy p50 latency by over 12x.
- Replaced per-query thread creation with persistent worker pools for index scanning, folder-size aggregation and multi-drive queries, parallelized index relayout sorting (1.4x to 1.6x faster builds) and fused block summary construction into a single pass.
- Eliminated up to 40 synchronous disk attribute syscalls per keystroke in the launcher by reading directory flags directly from the service protocol, switched learned-history ranking to O(1) per-query lookup, cached fixed-drive enumeration and sped up ACL visibility caching with a fast non-cryptographic hasher.

### 简体中文

深度优化索引服务与启动器的搜索算法、并发线程池和系统调用，在保持低内存占用的前提下显著提升建索引、精确与模糊搜索以及每次按键的响应速度。

- 新增每 64 条一组的块级字符位图（仅占 0.125 字节/项），结合共享下界剪枝、更紧凑的模糊评分上界和窄窗口动态规划，百万级文件搜索 p50 延迟降低超 14 倍，模糊搜索 p50 延迟降低超 12 倍。
- 使用常驻工作线程池替代每次查询新建线程，用于索引扫描、文件夹体积统计和多盘并行查询；并行化索引重排排序（构建提速 1.4 至 1.6 倍）并将块摘要合并为单次遍历。
- 通过直接从服务协议获取目录标志，消除启动器每次按键多达 40 次同步磁盘属性系统调用；将学习历史排序优化为单次查询 O(1) 查找，缓存固定磁盘检测并使用高速非加密哈希加速权限可见性缓存。

### 日本語

インデックスサービスとランチャー双方の検索アルゴリズム、並列スレッド運用、システムコールを大幅に最適化し、低いメモリ使用量を保ったままインデックス構築・検索・ファジー検索・キー入力応答を大きく高速化しました。

- 64 件単位のブロック文字ビットマスク（1 件あたり 0.125 バイト）と共有スコア下限による枝刈り、厳密な上限評価、狭ウィンドウ動的計画法を導入し、100 万ファイル検索の p50 レイテンシを 14 倍以上、ファジー検索の p50 を 12 倍以上短縮しました。
- クエリごとのスレッド生成を常駐ワーカープールへ置き換え、インデックス走査・フォルダ容量集計・複数ドライブ検索のオーバーヘッドを削減するとともに、再配置ソートの並列化（構築 1.4 から 1.6 倍高速化）とブロック集計の 1 パス化を行いました。
- サービスプロトコルからディレクトリ種別を直接受け取ることで、ランチャーのキー入力ごとに発生していた最大 40 回の同期ディスク属性呼び出しを撤廃し、学習履歴ランキングの O(1) 参照化、固定ドライブ列挙のキャッシュ、高速ハッシュによる権限キャッシュ最適化を実施しました。

### Русский

Глубоко оптимизированы алгоритмы поиска, многопоточность и системные вызовы в службе индексации и окне поиска: заметно ускорены построение индекса, обычный и нечёткий поиск, а также отклик на каждое нажатие клавиши без роста потребления памяти.

- Добавлены битовые маски символов на блоки по 64 записи (0,125 байта на элемент) вместе с общим порогом отсечения, точной верхней оценкой и узким окном динамического программирования, что ускорило медианный поиск по миллиону файлов более чем в 14 раз и нечёткий поиск более чем в 12 раз.
- Создание потоков на каждый запрос заменено постоянными пулами воркеров для сканирования, подсчёта размеров папок и параллельного опроса дисков; распараллелена сортировка пересборки индекса (ускорение в 1,4 до 1,6 раза) и объединено построение сводок блоков в один проход.
- Устранено до 40 синхронных обращений к атрибутам диска на каждое нажатие клавиши в лаунчере за счёт передачи признака папки прямо из службы; ранжирование истории переведено на O(1)-поиск по запросу, кэшируется список фиксированных дисков и ускорен кэш проверки прав доступа.

### 한국어

인덱싱 서비스와 런처 전반의 검색 알고리즘, 스레드 풀, 시스템 호출을 대폭 최적화해 낮은 메모리 사용량을 유지하면서도 색인 생성, 일반·퍼지 검색 및 키 입력 반응 속도를 크게 끌어올렸습니다.

- 64개 항목 단위 블록 문자 비트마스크(항목당 0.125바이트)와 공유 하한 가지치기, 정밀 상한 계산, 좁은 창 동적 계획법을 적용해 100만 파일 기준 검색 p50 지연을 14배 이상, 퍼지 검색 p50 지연을 12배 이상 단축했습니다.
- 쿼리마다 새 스레드를 만들던 방식을 상주 워커 풀로 교체해 인덱스 스캔, 폴더 크기 집계, 다중 드라이브 병렬 조회 오버헤드를 줄이고, 재정렬 병렬화(빌드 1.4배에서 1.6배 향상)와 블록 요약 단일 패스화를 적용했습니다.
- 서비스 프로토콜에서 디렉터리 여부를 직접 받아 런처 키 입력당 최대 40회 발생하던 동기 디스크 속성 조회를 제거하고, 학습 이력 순위 계산의 O(1) 조회화, 고정 드라이브 목록 캐싱, 고속 해시 기반 접근 권한 캐시 최적화를 수행했습니다.

### Español

Se optimizaron en profundidad los algoritmos de búsqueda, la concurrencia y las llamadas al sistema tanto en el servicio de indexación como en el lanzador, acelerando varias veces la indexación, las búsquedas y la respuesta por pulsación sin aumentar el uso de memoria.

- Se añadieron máscaras de bits de caracteres por bloques de 64 entradas (0,125 bytes por elemento) junto con poda por umbral compartido, cotas superiores más ajustadas y programación dinámica de ventana estrecha, reduciendo en más de 14 veces la latencia p50 sobre un millón de archivos y en más de 12 veces la búsqueda aproximada.
- Se sustituyó la creación de hilos por consulta por grupos de trabajadores persistentes para el escaneo, el cálculo de tamaños de carpetas y las consultas en varios discos; además se paralelizó la ordenación del índice (construcción entre 1,4 y 1,6 veces más rápida) y se unificó el resumen de bloques en una sola pasada.
- Se eliminaron hasta 40 llamadas síncronas a atributos de disco por pulsación en el lanzador leyendo el tipo de carpeta directamente del protocolo del servicio, se pasó el historial aprendido a búsqueda O(1) por consulta, se almacenó en caché la detección de discos fijos y se aceleró la caché de permisos ACL.

### Français

Optimisation approfondie des algorithmes de recherche, de la concurrence et des appels système dans le service d’indexation comme dans le lanceur, multipliant la vitesse d’indexation, de recherche et de réactivité à la frappe sans augmenter l’empreinte mémoire.

- Ajout de masques binaires de caractères par blocs de 64 entrées (0,125 octet par élément) combinés à un élagage par seuil partagé, des bornes supérieures plus serrées et une programmation dynamique à fenêtre réduite, divisant par plus de 14 la latence médiane sur un million de fichiers et par plus de 12 celle de la recherche floue.
- Remplacement de la création de threads par requête par des pools persistants pour l’analyse, le calcul de taille des dossiers et les requêtes multidisques ; parallélisation du tri de reconstruction (1,4 à 1,6 fois plus rapide) et fusion du résumé de blocs en une seule passe.
- Suppression de jusqu’à 40 appels disque synchrones par frappe dans le lanceur en transmettant directement l’indicateur de dossier depuis le service, passage du classement de l’historique appris en O(1) par requête, mise en cache des disques fixes et accélération du cache de visibilité ACL.

### Deutsch

Suchalgorithmen, Nebenläufigkeit und Systemaufrufe wurden im Indexdienst wie auch im Launcher tiefgreifend optimiert, was Indexaufbau, Suche, unscharfe Suche und Tastenreaktion bei unverändert niedrigem Speicherbedarf um ein Vielfaches beschleunigt.

- 64-Einträge-Block-Zeichenbitmasken (0,125 Byte pro Eintrag) kombiniert mit geteilter Schwellenwert-Beschneidung, engeren Obergrenzen und dynamischer Programmierung mit schmalem Fenster senken die p50-Suchlatenz bei einer Million Dateien um über das 14-Fache und die der unscharfen Suche um über das 12-Fache.
- Die Thread-Erzeugung pro Abfrage wurde durch dauerhafte Worker-Pools für Scans, Ordnergrößen und Mehrfachlaufwerke ersetzt; zudem wurden die Neuaufbau-Sortierung parallelisiert (1,4- bis 1,6-mal schneller) und Blockzusammenfassungen in einem Durchlauf vereint.
- Durch direkte Übertragung des Ordner-Flags im Dienstprotokoll entfallen bis zu 40 synchrone Datenträger-Attributabfragen pro Tastendruck im Launcher; die gelernte Verlaufswertung arbeitet nun in O(1) pro Abfrage, feste Laufwerke werden zwischengespeichert und der ACL-Sichtbarkeitscache nutzt einen schnellen Hasher.

## v0.2.41

### Tiếng Việt

Cải thiện mạnh độ dễ đọc và độ tách nền của Kính lỏng trên cả chế độ Sáng lẫn Tối, giúp chữ luôn rõ nét trên cửa sổ trắng nhiều chữ, màn hình tối hay hình nền nhiều màu.

- Tách riêng độ mờ và độ phủ giữa vùng đọc chữ và viền cong: lõi kính làm mờ mịn 26 px để hòa tan hoàn toàn chữ và chi tiết rối phía sau, trong khi dải viền cong vẫn giữ độ trong và hiệu ứng khúc xạ Kính lỏng.
- Thêm bóng đổ nổi mềm xung quanh thanh tìm kiếm và bảng kết quả (bằng shader trực tiếp cho Kính lỏng và Direct2D cho Kính mờ chuẩn, Nhẹ máy) để khung nổi rõ khỏi các cửa sổ trắng phía sau.
- Nâng độ tương phản cho chữ phụ, đường dẫn, phím gợi ý và bề mặt kính thích ứng theo độ sáng nền, kèm kiểm thử tự động xác nhận độ tương phản trên nền trắng, nền tối và nền nhiều màu.

### English

Significantly improved Liquid Glass legibility and visual separation across both Light and Dark themes so text stays crisp over dense white pages, dark editors and colorful wallpapers.

- Separated interior reading-area optics from the curved outer bezel: the interior now applies a smooth 26 px frost and balanced surface tint to dissolve background text clutter completely, while the curved rim stays translucent and refractive.
- Added a soft floating elevation drop shadow around the search bar and results sheet (rendered directly in `lens.hlsl` for Liquid Glass and via Direct2D for Standard and Lite) so light glass separates cleanly from white windows.
- Boosted contrast for subtitles, paths, keycaps and adaptive glass tinting, backed by a composited readability regression test covering white pages, dark IDEs and colorful wallpapers.

### 简体中文

大幅提升浅色与深色模式下液态玻璃的文字可读性与层次分离，无论在密集白底页面、深色编辑器还是彩色壁纸上都能清晰辨认。

- 分离文字阅读区与边缘曲面的光学参数：内部采用平滑的 26 px 磨砂与均衡底色，彻底柔化背后文字干扰，同时外围曲面边框保持通透折射质感。
- 为搜索栏和结果面板增加柔和悬浮阴影（液态玻璃由 `lens.hlsl` 直接渲染，标准毛玻璃与轻量模式由 Direct2D 绘制），使浅色窗口在白色背景上轮廓分明。
- 提高副标题、路径、快捷键提示与自适应玻璃底色的对比度，并新增覆盖白底页面、深色编辑器与彩色壁纸的合成可读性回归测试。

### 日本語

ライト・ダーク両モードでリキッドグラスの文字の読みやすさと背景からの分離感を大幅に改善し、文字の多い白い画面やダーク画面、カラフルな壁紙の上でもくっきり見やすくしました。

- 文字領域と外周ベゼルの光学処理を分離し、中央部は滑らかな 26 px ぼかしと均一な色調で背後の文字の映り込みを抑えつつ、曲面リムは透明な屈折感を保ちます。
- 検索バーと結果パネルに柔らかなドロップシャドウを追加し（リキッドグラスは `lens.hlsl`、標準グラスと軽量は Direct2D で描画）、白いウィンドウ上でも浮かび上がって見えるようにしました。
- サブタイトル、パス、キー表示、適応ガラス色調のコントラストを引き上げ、白画面・ダーク IDE・壁紙上での合成可読性テストを追加しました。

### Русский

Существенно улучшены читаемость текста и визуальное отделение «Жидкого стекла» в светлой и тёмной темах поверх белых документов, тёмных редакторов и ярких обоев.

- Оптика центральной зоны отделена от изогнутой кромки: внутри применяется плавное размытие 26 px и сбалансированный тон, полностью убирающий мельтешение текста на фоне, а по краю сохраняется прозрачное преломление.
- Добавлена мягкая тень вокруг строки поиска и панели результатов (в `lens.hlsl` для «Жидкого стекла» и через Direct2D для «Обычного стекла» и «Лёгкого»), чтобы светлое окно чётко отделялось от белых окон.
- Повышен контраст подписей, путей, подсказок клавиш и адаптивного тонирования, а также добавлен регрессионный тест читаемости композиции на белом, тёмном и цветном фоне.

### 한국어

라이트와 다크 테마 모두에서 리퀴드 글래스의 텍스트 가독성과 배경 분리감을 크게 높여, 글자가 많은 흰 창이나 다크 에디터, 화려한 배경화면 위에서도 또렷하게 보이도록 개선했습니다.

- 텍스트가 놓이는 내부와 곡면 테두리의 광학 처리를 분리해 내부는 부드러운 26 px 블러와 균형 잡힌 틴트로 뒤쪽 글자 비침을 없애고, 가장자리 베젤은 투명한 굴절감을 유지합니다.
- 검색창과 결과 패널 주변에 부드러운 입체 그림자를 추가해(리퀴드 글래스는 `lens.hlsl`, 기본 글래스·가볍게는 Direct2D 렌더링) 흰 배경 창 위에서도 경계가 분명하게 드러납니다.
- 보조 텍스트, 경로, 단축키 표시와 적응형 유리 틴트 대비를 강화하고 흰 창·다크 IDE·배경화면 합성 가독성 회귀 테스트를 추가했습니다.

### Español

Se mejoraron notablemente la legibilidad y la separación visual de Cristal líquido en los temas Claro y Oscuro, manteniendo el texto nítido sobre páginas blancas densas, editores oscuros y fondos coloridos.

- Se separó la óptica del interior respecto al borde curvo: la zona de lectura aplica un desenfoque suave de 26 px y un tinte equilibrado para eliminar el ruido del texto trasero, mientras el bisel conserva la refracción translúcida.
- Se añadió una sombra flotante suave alrededor de la barra de búsqueda y el panel de resultados (directamente en `lens.hlsl` para Cristal líquido y en Direct2D para Estándar y Ligero) para despegar el cristal claro de ventanas blancas.
- Se aumentó el contraste de subtítulos, rutas, teclas y tinte adaptativo, con pruebas automáticas de legibilidad compuesta sobre páginas blancas, editores oscuros y fondos coloridos.

### Français

Amélioration majeure de la lisibilité et de la séparation visuelle de Verre liquide en thèmes Clair et Sombre, afin que le texte reste net sur les pages blanches denses, les éditeurs sombres et les fonds colorés.

- Séparation optique entre la zone de lecture et le biseau courbé : l’intérieur applique un flou doux de 26 px et une teinte équilibrée qui effacent le bruit du texte arrière, tandis que le bord conserve sa réfraction limpide.
- Ajout d’une ombre portée flottante douce autour de la barre de recherche et du panneau de résultats (dans `lens.hlsl` pour Verre liquide et via Direct2D pour Standard et Léger) pour détacher nettement le verre clair des fenêtres blanches.
- Renforcement du contraste des sous-titres, chemins, touches et teintes adaptatives, accompagné d’un test de régression composite sur fond blanc, éditeur sombre et fond d’écran coloré.

### Deutsch

Lesbarkeit und visuelle Abgrenzung von Flüssigglas wurden im hellen und dunklen Design deutlich verbessert, sodass Text über dichten weißen Seiten, dunklen Editoren und farbigen Hintergründen klar bleibt.

- Die Optik des inneren Lesebereichs wurde vom gewölbten Rand getrennt: Innen sorgt eine weiche 26-px-Unschärfe mit ausgewogener Tönung dafür, dass Hintergrundtext nicht mehr durchscheint, während die Kante lichtdurchlässig und brechend bleibt.
- Suchleiste und Ergebnispanel erhielten einen weichen Schwebeschatten (direkt in `lens.hlsl` für Flüssigglas sowie über Direct2D für Standard-Glas und Leicht), damit helles Glas sich sauber von weißen Fenstern abhebt.
- Der Kontrast für Untertitel, Pfade, Tastenkappen und adaptive Glastönung wurde erhöht und durch einen zusammengesetzten Lesbarkeitstest auf hellem, dunklem und farbigem Hintergrund abgesichert.

## v0.2.40

### Tiếng Việt

Tách riêng tùy chọn chế độ sáng/tối (Tự động, Tối, Sáng) đồng bộ toàn bộ giao diện và tinh chỉnh lại quang học Kính lỏng để kính trong trẻo, không bị đục trên cả nền sáng lẫn nền tối.

- Thêm mục Giao diện (Tự động / Tối / Sáng, tương ứng khóa `theme` trong `settings.ini`, mặc định Tự động theo Windows) trong Cài đặt > Chung, đồng bộ nhất quán giữa trình khởi chạy, menu chuột phải, menu khay hệ thống và cửa sổ Cài đặt.
- Hỗ trợ Kính lỏng khúc xạ Direct3D 11 cho cả chế độ Sáng và Tối, kết hợp độ mờ gọn hơn, viền mảnh tách nền tốt trên cửa sổ trắng và hấp thụ quang học cho kính tối để không còn cảm giác đục xám hay trắng đục.
- Rút gọn mục Hiệu ứng kính còn 3 vật liệu rõ ràng (Kính lỏng, Kính mờ chuẩn, Nhẹ máy), mỗi vật liệu đều có đủ bản Sáng và Tối; cấu hình cũ `glass_style=light` tự động chuyển sang `theme=light` với Kính lỏng.

### English

Added a unified Theme setting (Auto, Dark, Light) synchronized across every window and refined Liquid Glass optics so both Light and Dark glass look crisp and clear instead of cloudy.

- Added a Theme selector (Auto / Dark / Light, stored as `theme` in `settings.ini`, defaulting to Auto following Windows) under Settings > General, keeping the launcher, context menus, tray menu and Settings window in sync.
- Enabled the Direct3D 11 refracting Liquid Glass lens for both Light and Dark themes, with cleaner frost levels, a crisp hairline perimeter on white windows, and smoked light absorption on dark glass to eliminate murky gray or milky white haze.
- Streamlined Appearance to three materials (Liquid Glass, Standard Glass and Lite), each with tailored Light and Dark palettes; existing `glass_style=light` configs migrate automatically to Light Liquid Glass.

### 简体中文

新增全局主题切换（自动、深色、浅色）并重新调校液态玻璃光学效果，让浅色与深色玻璃在任意背景下都清透自然、不再发灰发白。

- 在“设置 > 常规”中新增“主题”选项（自动 / 深色 / 浅色，对应 `settings.ini` 中的 `theme`，默认自动跟随 Windows），让启动器、右键菜单、托盘菜单与设置窗口保持一致。
- 为浅色与深色模式同时启用 Direct3D 11 折射液态玻璃镜头，配合更通透的雾度、白色窗口上的细腻边框以及深色玻璃的吸光衰减，消除浑浊发灰与乳白感。
- 将“外观效果”精简为液态玻璃、标准毛玻璃和轻量三种材质，均提供浅色与深色配色；旧配置中的 `glass_style=light` 会自动迁移为浅色液态玻璃。

### 日本語

すべてのウィンドウで同期するテーマ設定（自動・ダーク・ライト）を追加し、ライト・ダーク両モードで濁りのない透明感が出るようリキッドグラスの光学表現を調整しました。

- 「設定 > 一般」に「テーマ」（自動 / ダーク / ライト、`settings.ini` の `theme`、既定は Windows に連動する自動）を追加し、ランチャー、コンテキストメニュー、トレイメニュー、設定画面を統一しました。
- ライト・ダーク両方で Direct3D 11 屈折リキッドグラスレンズを有効にし、ぼかし量・白いウィンドウ上での極細エッジ・ダークガラスの光吸収を調整して白濁やくすみを解消しました。
- 「外観」をリキッドグラス、標準グラス、軽量の 3 種類に整理し、それぞれにライト・ダーク配色を用意しました。従来の `glass_style=light` は自動でライトのリキッドグラスへ移行されます。

### Русский

Добавлен единый выбор темы (Авто, Тёмная, Светлая) для всех окон и перенастроена оптика «Жидкого стекла», чтобы стекло оставалось чистым и прозрачным без мутности.

- В разделе Настройки > Общие появился пункт «Тема» (Авто / Тёмная / Светлая, ключ `theme` в `settings.ini`, по умолчанию Авто по системе), синхронизирующий окно поиска, контекстные меню, меню трея и настройки.
- Преломляющая линза Direct3D 11 в режиме «Жидкое стекло» теперь работает и в светлой, и в тёмной теме, с более чистым размытием, тонкой кромкой на белых окнах и оптическим затемнением для тёмного стекла без мутно-серой дымки.
- Список «Оформление» упрощён до трёх материалов («Жидкое стекло», «Обычное стекло», «Лёгкий»), каждый со светлой и тёмной палитрой; прежний параметр `glass_style=light` автоматически переносится на светлое «Жидкое стекло».

### 한국어

모든 창에 동기화되는 테마 설정(자동, 다크, 라이트)을 추가하고, 라이트와 다크 모두 탁하지 않고 투명하게 보이도록 리퀴드 글래스 광학 표현을 다듬었습니다.

- 설정 > 일반에 테마 선택(자동 / 다크 / 라이트, `settings.ini`의 `theme`, 기본값은 Windows 설정을 따르는 자동)을 추가해 런처, 컨텍스트 메뉴, 트레이 메뉴, 설정 창을 일관되게 맞췄습니다.
- 라이트와 다크 테마 모두에서 Direct3D 11 굴절 리퀴드 글래스 렌즈를 사용하며, 더 선명한 블러, 흰 창 위에서도 또렷한 테두리, 다크 글래스의 광흡수 보정으로 뿌연 회색·우윳빛 느낌을 없앴습니다.
- 화면 스타일을 리퀴드 글래스, 기본 글래스, 가볍게 3가지로 정리하고 각 스타일에 라이트/다크 팔레트를 제공하며, 기존 `glass_style=light` 설정은 라이트 리퀴드 글래스로 자동 전환됩니다.

### Español

Se añadió un ajuste unificado de Tema (Automático, Oscuro, Claro) sincronizado en todas las ventanas y se ajustó la óptica de Cristal líquido para eliminar el aspecto opaco o turbio.

- Se incorporó el selector Tema (Automático / Oscuro / Claro, clave `theme` en `settings.ini`, por defecto Automático según Windows) en Configuración > General para sincronizar el lanzador, los menús contextuales, el menú de bandeja y Configuración.
- Se activó la lente refractiva Direct3D 11 de Cristal líquido tanto en tema Claro como Oscuro, con un desenfoque más limpio, borde sutil definido sobre ventanas blancas y absorción óptica en cristal oscuro para evitar tonos grisáceos o lechosos.
- Se simplificó Apariencia a tres materiales (Cristal líquido, Cristal estándar y Ligero), cada uno con variantes Clara y Oscura; la configuración anterior `glass_style=light` migra automáticamente a Cristal líquido claro.

### Français

Ajout d’un réglage de Thème unifié (Automatique, Sombre, Clair) synchronisé sur toutes les fenêtres et réglage optique de Verre liquide pour un rendu limpide sans voile terne.

- Ajout du choix Thème (Automatique / Sombre / Clair, clé `theme` dans `settings.ini`, Automatique par défaut selon Windows) dans Paramètres > Général afin de synchroniser le lanceur, les menus contextuels, le menu de la barre d’état et Paramètres.
- Activation de la lentille réfractive Direct3D 11 de Verre liquide en mode Clair comme en mode Sombre, avec un flou plus net, une fine bordure lisible sur fond blanc et une absorption optique du verre sombre qui supprime l’aspect grisâtre ou laiteux.
- Simplification d’Apparence à trois styles (Verre liquide, Verre standard et Léger), chacun décliné en Clair et Sombre ; l’ancienne valeur `glass_style=light` migre automatiquement vers Verre liquide clair.

### Deutsch

Eine einheitliche Design-Auswahl (Automatisch, Dunkel, Hell) für alle Fenster wurde ergänzt und die Optik von Flüssigglas überarbeitet, sodass helle und dunkle Glasflächen klar statt milchig wirken.

- Unter Einstellungen > Allgemein gibt es nun die Option Design (Automatisch / Dunkel / Hell, Schlüssel `theme` in `settings.ini`, standardmäßig Automatisch nach Windows), die Launcher, Kontextmenüs, Infoleisten-Menü und Einstellungen synchron hält.
- Die brechende Direct3D-11-Linse von Flüssigglas arbeitet nun im hellen wie im dunklen Design, mit saubererer Unschärfe, feiner Kontur auf weißen Fenstern und optischer Lichtabsorption bei dunklem Glas gegen grauen oder milchigen Schleier.
- Das Erscheinungsbild wurde auf drei Materialien (Flüssigglas, Standard-Glas, Leicht) mit jeweils heller und dunkler Palette gestrafft; ältere Einträge mit `glass_style=light` werden automatisch auf helles Flüssigglas umgestellt.

## v0.2.39

### Tiếng Việt

Tối ưu toàn diện tốc độ khung hình hoạt ảnh và đường vẽ đồ họa Kính lỏng, giúp giao diện mượt đúng tần số quét thực của màn hình (60/120/144/240 Hz).

- Thay bộ hẹn giờ `SetTimer` lệch pha bằng đồng hồ đồng bộ VBlank (`DwmFlush`) cho cả trình khởi chạy, menu chuột phải và cửa sổ Cài đặt, đồng thời chuyển mô phỏng lò xo sang nghiệm giải tích dạng đóng để hoạt ảnh mượt đều không khựng và giữ 0% CPU lúc nhàn rỗi.
- Tách lớp kính khúc xạ sang một lớp vẽ riêng có bộ đệm khung: khi gõ chữ, trượt thanh chọn hay cuộn danh sách không phải chạy lại đổ bóng kính, khi mở hoặc đóng cửa sổ không phải vẽ lại bề mặt, và khi bật Kính sống không phải vẽ lại chữ.
- Tối ưu thuật toán đổ bóng GPU bằng đạo hàm trường khoảng cách giải tích trong `lens.hlsl` (giảm một nửa thời gian vẽ GPU) và làm mờ Gauss lấy mẫu tuyến tính trong `frost.hlsl`, kết hợp chụp nền không sao chép trung gian và bỏ độ trễ 110 ms khi mở bảng kết quả.
- Bỏ lớp dựng trung gian thừa khi bảng kết quả đã hiện đủ độ rõ và lưu đệm bố cục chữ DirectWrite cùng vị trí tô đậm kết quả tìm kiếm để giảm mạnh tải CPU mỗi khung hình.

### English

Overhauled animation pacing and the Liquid Glass rendering pipeline so motion runs smoothly at the display's native refresh rate (60/120/144/240 Hz).

- Replaced out-of-phase `SetTimer` ticks with a VBlank-synchronized `DwmFlush` frame clock across the launcher, context menus and Settings window, and switched spring physics to an exact closed-form analytical solver for jitter-free motion with 0% idle CPU.
- Separated the refracting glass lens into its own cached composition layer so typing, selection glides and scrolling skip lens shader work completely, open/close presence transitions update only DWM opacity and scale, and live glass refreshes skip Direct2D text redraws.
- Optimized GPU shaders with analytical SDF gradients in `lens.hlsl` (cutting lens GPU time in half) and hardware linear-sampled Gaussian blur in `frost.hlsl`, paired with zero-copy DIB backdrop upload and removal of the 110 ms panel reveal delay.
- Removed redundant offscreen `PushLayer` passes at full opacity and cached DirectWrite row text layouts and fuzzy highlight ranges across frames.

### 简体中文

全面优化动画帧率节奏与液态玻璃渲染管线，使界面在 60/120/144/240 Hz 等各类刷新率屏幕上都保持顺滑。

- 用基于 `DwmFlush` 的垂直同步帧时钟替代不同步的 `SetTimer`，覆盖启动器、右键菜单和设置窗口，并将弹簧物理改为精确解析解，消除掉帧抖动且空闲时保持 0% CPU。
- 将折射玻璃镜头拆分至独立的带缓存合成层：输入文字、切换选中条和滚动列表时完全跳过镜头着色器，窗口打开和关闭动画仅更新 DWM 透明度与缩放，动态玻璃刷新时无需重绘 Direct2D 文字。
- 使用 `lens.hlsl` 解析距离场梯度（镜头 GPU 耗时减半）与 `frost.hlsl` 硬件线性采样高斯模糊优化着色器，并改为零拷贝背景上传、移除结果面板 110 ms 的人为延迟。
- 移除满不透明度下的多余离屏 `PushLayer` 通道，并跨帧缓存 DirectWrite 文本布局与模糊匹配高亮范围。

### 日本語

アニメーションのフレーム制御とリキッドグラスの描画パイプラインを全面的に最適化し、60/120/144/240 Hz などの画面リフレッシュレートに合わせて滑らかに動作するようにしました。

- ランチャー、コンテキストメニュー、設定画面の `SetTimer` を `DwmFlush` による VBlank 同期フレームクロックへ置き換え、スプリング計算を厳密な解析解に変更してカクつきを解消し、待機時 CPU 負荷 0% を維持します。
- 屈折ガラスレンズをキャッシュ付きの独立コンポジション層へ分離し、入力や選択移動・スクロール時はレンズ描画を省略、開閉アニメーションは DWM の不透明度と拡大縮小のみ更新、ライブガラス更新時は Direct2D テキスト再描画を省略します。
- `lens.hlsl` の解析的 SDF 勾配（レンズ GPU 時間を約半減）と `frost.hlsl` の線形補間ガウスぼかしでシェーダーを高速化し、ゼロコピー背景転送とパネル表示時の 110 ms 遅延削除を実施しました。
- 完全不透明時の不要なオフスクリーン `PushLayer` を省き、DirectWrite の行テキストレイアウトと強調表示範囲をフレーム間でキャッシュするようにしました。

### Русский

Полностью оптимизированы ритм анимаций и конвейер отрисовки «Жидкого стекла» для плавной работы на родной частоте экрана (60/120/144/240 Гц).

- Таймеры `SetTimer` в окне поиска, контекстных меню и настройках заменены на VBlank-синхронизированный тактовый цикл `DwmFlush`, а физика пружин переведена на точное аналитическое решение без рывков и с нулевой нагрузкой CPU в простое.
- Преломляющая линза вынесена в отдельный кэшируемый слой композиции: ввод текста, скольжение выделения и прокрутка больше не запускают шейдер линзы, анимации открытия и закрытия обновляют только прозрачность и масштаб в DWM, а «Живое стекло» не перерисовывает текст Direct2D.
- Шейдеры ускорены за счёт аналитического градиента SDF в `lens.hlsl` (время GPU линзы сокращено вдвое) и билинейного размытия Гаусса в `frost.hlsl`; добавлена загрузка фона без лишнего копирования и убрана задержка 110 мс при раскрытии панели.
- Убран лишний промежуточный `PushLayer` при полной непрозрачности, а макеты текста DirectWrite и диапазоны подсветки совпадений кэшируются между кадрами.

### 한국어

애니메이션 프레임 동기화와 리퀴드 글래스 렌더링 파이프라인을 전면 최적화해 60/120/144/240 Hz 화면 주사율에 맞춰 매끄럽게 동작하도록 개선했습니다.

- 런처, 컨텍스트 메뉴 및 설정 창의 비동기 `SetTimer`를 `DwmFlush` 기반 VBlank 동기 프레임 클록으로 교체하고 스프링 물리 계산을 정확한 해석 해로 변경해 끊김을 없애며 유휴 시 CPU 0%를 유지합니다.
- 굴절 유리 렌즈를 캐시되는 별도 컴포지션 레이어로 분리해 입력·선택 이동·스크롤 시 렌즈 셰이더를 건너뛰고, 창 열기/닫기 시 DWM 불투명도와 크기만 갱신하며, 실시간 유리 배경 갱신 시 Direct2D 텍스트를 다시 그리지 않습니다.
- `lens.hlsl`의 해석적 SDF 그래디언트(렌즈 GPU 시간 절반 단축)와 `frost.hlsl`의 선형 샘플링 가우시안 블러로 셰이더를 최적화하고, 제로 카피 배경 업로드와 패널 표시 110 ms 지연 제거를 적용했습니다.
- 완전 불투명 상태의 불필요한 오프스크린 `PushLayer`를 제거하고 DirectWrite 텍스트 레이아웃과 강조 범위를 프레임 간 캐시합니다.

### Español

Se optimizaron por completo el ritmo de las animaciones y el flujo gráfico de Cristal líquido para ofrecer fluidez a la frecuencia nativa de la pantalla (60/120/144/240 Hz).

- Se reemplazaron los temporizadores `SetTimer` en el lanzador, los menús contextuales y Configuración por un reloj sincronizado con VBlank (`DwmFlush`) y un cálculo analítico exacto para los resortes, eliminando tirones y manteniendo 0% de CPU en reposo.
- Se separó la lente refractiva en su propia capa de composición en caché: escribir, deslizar la selección y desplazarse omiten el shader de lente, abrir y cerrar solo ajustan opacidad y escala en DWM, y Cristal en vivo no redibuja el texto Direct2D.
- Se optimizaron los shaders con gradientes SDF analíticos en `lens.hlsl` (reduciendo a la mitad el tiempo de GPU) y desenfoque gaussiano con muestreo lineal en `frost.hlsl`, junto con carga de fondo sin copias intermedias y la eliminación del retraso de 110 ms al abrir el panel.
- Se eliminó el paso `PushLayer` innecesario con opacidad completa y se almacenaron en caché los diseños de texto DirectWrite y los rangos resaltados entre fotogramas.

### Français

Refonte complète de la cadence des animations et du pipeline graphique Verre liquide pour une fluidité constante à la fréquence native de l’écran (60/120/144/240 Hz).

- Remplacement des minuteurs `SetTimer` par une horloge synchronisée sur le VBlank (`DwmFlush`) dans le lanceur, les menus contextuels et Paramètres, avec résolution analytique exacte des ressorts sans saccades et 0 % de CPU au repos.
- Séparation de la lentille réfractive dans sa propre couche de composition mise en cache : la saisie, le glissement de sélection et le défilement évitent le shader de lentille, l’ouverture et la fermeture ne modifient que l’opacité et l’échelle DWM, et Verre en direct ne redessine pas le texte Direct2D.
- Optimisation des shaders via des gradients SDF analytiques dans `lens.hlsl` (temps GPU divisé par deux) et un flou gaussien à échantillonnage linéaire dans `frost.hlsl`, avec transfert d’arrière-plan sans copie intermédiaire et suppression du délai de 110 ms à l’ouverture du panneau.
- Suppression du `PushLayer` hors écran inutile à pleine opacité et mise en cache des mises en page DirectWrite et plages mises en évidence entre les images.

### Deutsch

Animations-Timing und die Grafik-Pipeline von Flüssigglas wurden grundlegend optimiert, sodass Bewegungen flüssig mit der nativen Bildwiederholrate (60/120/144/240 Hz) laufen.

- Ungenaue `SetTimer`-Takte in Launcher, Kontextmenüs und Einstellungen wurden durch einen VBlank-synchronisierten `DwmFlush`-Taktgeber und eine exakte analytische Federlösung ersetzt, ohne Ruckler und mit 0 % CPU im Leerlauf.
- Die brechende Glaslinse liegt nun in einer eigenen zwischengespeicherten Kompositionsebene: Tippen, Auswahlwechsel und Scrollen überspringen den Linsen-Shader vollständig, Ein- und Ausblenden aktualisieren nur DWM-Deckkraft und Skalierung, und Live-Glas zeichnet Direct2D-Text nicht neu.
- Shader wurden mit analytischen SDF-Gradienten in `lens.hlsl` (halbe GPU-Zeit) und linear abgetastetem Gauß-Weichzeichner in `frost.hlsl` beschleunigt, ergänzt um kopierfreien Hintergrund-Upload und das Entfernen der 110-ms-Verzögerung beim Öffnen der Ergebnisliste.
- Überflüssige Offscreen-`PushLayer`-Durchläufe bei voller Deckkraft wurden entfernt und DirectWrite-Textlayouts samt Hervorhebungen bildübergreifend zwischengespeichert.

## v0.2.38

### Tiếng Việt

Thêm hiệu ứng Kính lỏng khúc xạ thật bằng Direct3D 11, hoạt ảnh lò xo mượt toàn giao diện và sửa thứ tự ưu tiên lũy thừa trong máy tính.

- Bổ sung hiệu ứng kính khúc xạ thời gian thực cho chế độ Kính lỏng (Liquid Glass) trên GPU phần cứng cùng bộ đổ bóng làm mờ nhẹ bộ nhớ, tự động dự phòng trên máy không hỗ trợ hoặc khi bật Tương phản cao.
- Thêm công tắc Kính sống theo màn hình trong Cài đặt > Chung (tương ứng khóa `live_glass`, mặc định tắt) để lớp Kính lỏng cập nhật theo nội dung đang chuyển động phía sau cửa sổ.
- Thêm hoạt ảnh lò xo mượt cho thanh chọn, nút lọc, danh sách kết quả, menu chuột phải và cửa sổ Cài đặt (tự tắt khi bật chế độ giảm chuyển động của Windows), đồng thời dùng chung thiết bị Direct3D cho Cài đặt để giảm bộ nhớ đồ họa.
- Sửa thứ tự ưu tiên toán tử trong máy tính tích hợp để tính lũy thừa trước dấu âm hoặc dương (`-2^2 = -4`, `(-2)^2 = 4`, `2^-2^2 = 0.0625`).

### English

Added a hardware-accelerated refracting Liquid Glass lens, spring animations across the interface, and a calculator exponent precedence fix.

- Added a Direct3D 11 refracting glass lens with a lightweight GPU frost shader for Liquid Glass on hardware GPUs, falling back automatically when hardware graphics are unavailable or High Contrast is enabled.
- Added an optional Live glass background toggle under Settings > General (`live_glass` in `settings.ini`, off by default) so Liquid Glass can track moving content behind the window.
- Added spring animations for selection highlights, filter chips, list transitions, context menus and the Settings window (respecting Windows reduced-motion settings), and shared the Direct3D device with Settings to lower GPU memory use.
- Fixed calculator operator precedence so exponentiation binds tighter than unary signs while preserving signed exponents and right-associativity (`-2^2 = -4`, `(-2)^2 = 4`, `2^-2^2 = 0.0625`).

### 简体中文

为液态玻璃新增 Direct3D 11 折射透镜效果与全局弹簧动画，并修复内置计算器的幂运算优先级。

- 在支持硬件 GPU 的设备上为液态玻璃新增 Direct3D 11 折射透镜与轻量级着色器模糊，并在无硬件加速或开启高对比度时自动回退。
- 在“设置 > 常规”中新增“动态玻璃背景”开关（对应 `settings.ini` 中的 `live_glass`，默认关闭），开启后液态玻璃可实时跟随窗口后方的动态画面。
- 为选中高亮、筛选标签、结果列表、右键菜单和设置窗口加入弹簧动画（遵循 Windows 减少动画设置），并让设置窗口共享 Direct3D 设备以降低显存占用。
- 修复计算器运算符优先级，使幂运算优先于一元正负号，同时保留带符号指数和右结合性（`-2^2 = -4`、`(-2)^2 = 4`、`2^-2^2 = 0.0625`）。

### 日本語

Direct3D 11 による屈折リキッドグラス効果とスプリングアニメーションを追加し、計算機のべき乗の優先順位を修正しました。

- ハードウェア GPU 環境のリキッドグラス向けに、軽量なぼかしシェーダーを備えた Direct3D 11 屈折ガラスレンズを追加しました。非対応環境やハイコントラスト有効時は自動的にフォールバックします。
- 「設定 > 一般」に「ライブガラス背景」スイッチ（`settings.ini` の `live_glass`、既定でオフ）を追加し、ウィンドウ背後の動きに合わせてリキッドグラスを更新できるようにしました。
- 選択ハイライト、フィルターチップ、結果リスト、コンテキストメニュー、設定画面にスプリングアニメーションを追加し（Windows の視覚効果削減設定に対応）、設定画面の Direct3D デバイス共有で GPU メモリ使用量を抑えました。
- 計算機の演算子優先順位を修正し、単項符号よりべき乗を先に評価するようにしました（`-2^2 = -4`、`(-2)^2 = 4`、`2^-2^2 = 0.0625`）。

### Русский

Добавлен эффект преломляющего «Жидкого стекла» на Direct3D 11, пружинные анимации интерфейса и исправлен приоритет возведения в степень в калькуляторе.

- Для режима «Жидкое стекло» на аппаратных GPU добавлена преломляющая линза Direct3D 11 с лёгким шейдерным размытием и автоматическим откатом без аппаратного ускорения или при высокой контрастности.
- В разделе Настройки > Общие появился переключатель «Живое стекло» (ключ `live_glass` в `settings.ini`, выключен по умолчанию), обновляющий фон «Жидкого стекла» вслед за содержимым за окном.
- Добавлены пружинные анимации выделения, фильтров, списков, контекстных меню и окна настроек (с учётом отключения анимаций в Windows), а окно настроек переведено на общее устройство Direct3D для экономии видеопамяти.
- Исправлен приоритет операторов в калькуляторе: возведение в степень выполняется раньше унарного знака с сохранением знака показателя и правой ассоциативности (`-2^2 = -4`, `(-2)^2 = 4`, `2^-2^2 = 0.0625`).

### 한국어

Direct3D 11 굴절 리퀴드 글래스 효과와 스프링 애니메이션을 추가하고 계산기의 거듭제곱 우선순위를 수정했습니다.

- 하드웨어 GPU 환경의 리퀴드 글래스에 경량 블러 셰이더를 사용하는 Direct3D 11 굴절 유리 렌즈를 추가했으며, 미지원 환경이나 고대비 모드에서는 자동으로 기본 렌더링으로 전환됩니다.
- 설정 > 일반에 실시간 유리 배경 스위치(`settings.ini`의 `live_glass`, 기본값 꺼짐)를 추가해 창 뒤의 움직이는 화면을 리퀴드 글래스에 반영할 수 있습니다.
- 선택 하이라이트, 필터 칩, 결과 목록, 컨텍스트 메뉴 및 설정 창에 스프링 애니메이션을 적용했고(Windows 애니메이션 줄이기 설정 준수), 설정 창이 Direct3D 장치를 공유하도록 개선해 GPU 메모리 사용량을 줄였습니다.
- 계산기에서 거듭제곱이 단항 부호보다 먼저 계산되도록 우선순위를 수정했습니다(`-2^2 = -4`, `(-2)^2 = 4`, `2^-2^2 = 0.0625`).

### Español

Se añadió un efecto de Cristal líquido con refracción por Direct3D 11, animaciones de resorte en la interfaz y una corrección de precedencia de potencias en la calculadora.

- Se incorporó una lente de cristal refractivo en Direct3D 11 con desenfoque ligero por shader para Cristal líquido en GPU por hardware, con respaldo automático cuando no hay aceleración o con Alto contraste activado.
- Se agregó el interruptor Cristal en vivo en Configuración > General (`live_glass` en `settings.ini`, desactivado por defecto) para que Cristal líquido siga el contenido en movimiento detrás de la ventana.
- Se añadieron animaciones de resorte en el selector, filtros, listas, menús contextuales y Configuración (respetando la opción de reducir animaciones de Windows), compartiendo el dispositivo Direct3D para reducir el uso de memoria GPU.
- Se corrigió la precedencia en la calculadora para evaluar las potencias antes de los signos unarios manteniendo exponentes con signo y asociatividad a la derecha (`-2^2 = -4`, `(-2)^2 = 4`, `2^-2^2 = 0.0625`).

### Français

Ajout d’un effet Verre liquide réfractif en Direct3D 11, d’animations à ressort dans l’interface et d’un correctif de priorité des puissances dans la calculatrice.

- Ajout d’une lentille réfractive Direct3D 11 avec flou shader léger pour Verre liquide sur GPU matériel, avec repli automatique sans accélération matérielle ou en contraste élevé.
- Ajout de l’interrupteur Verre en direct dans Paramètres > Général (`live_glass` dans `settings.ini`, désactivé par défaut) afin que Verre liquide suive le contenu animé derrière la fenêtre.
- Ajout d’animations à ressort pour la sélection, les filtres, les listes, les menus contextuels et Paramètres (en respectant la réduction des animations de Windows), avec partage du périphérique Direct3D pour réduire la mémoire GPU.
- Correction de la priorité des opérateurs dans la calculatrice afin d’évaluer les puissances avant les signes unaires tout en conservant les exposants signés et l’associativité à droite (`-2^2 = -4`, `(-2)^2 = 4`, `2^-2^2 = 0.0625`).

### Deutsch

Neuer Direct3D-11-Brechungseffekt für Flüssigglas, Federanimationen in der gesamten Oberfläche und korrigierte Potenzpriorität im Rechner.

- Für Flüssigglas auf Hardware-GPUs wurde eine brechende Direct3D-11-Glaslinse mit leichtem Shader-Weichzeichner hinzugefügt, mit automatischem Fallback ohne Hardware-GPU oder bei hohem Kontrast.
- Unter Einstellungen > Allgemein gibt es den optionalen Schalter Live-Glas (`live_glass` in `settings.ini`, standardmäßig aus), damit Flüssigglas bewegten Inhalten hinter dem Fenster folgt.
- Federanimationen für Auswahlhervorhebung, Filter-Chips, Listen, Kontextmenüs und Einstellungen hinzugefügt (unter Beachtung reduzierter Windows-Animationen) sowie gemeinsames Direct3D-Gerät für geringeren GPU-Speicherbedarf.
- Operatorpriorität im Rechner korrigiert, sodass Potenzen stärker binden als Vorzeichen bei gleichbleibender Rechtsassoziativität (`-2^2 = -4`, `(-2)^2 = 4`, `2^-2^2 = 0.0625`).

## v0.2.37

### Tiếng Việt

Thêm tùy chọn tắt hộp thoại xác nhận khi chạy các thao tác hệ thống trong Cài đặt.

- Bổ sung mục Thao tác hệ thống trong Cài đặt > Chung (tương ứng khóa `confirm_actions` trong `settings.ini`, mặc định bật) cho phép bỏ bước hỏi xác nhận trước khi khởi động lại, tắt máy, đăng xuất hoặc dọn sạch thùng rác.
- Thay đổi có hiệu lực ngay lập tức mà không cần khởi động lại Gonavo; hai thao tác Khóa máy và Ngủ vẫn chạy trực tiếp không hỏi xác nhận.

### English

Added an option in Settings to skip confirmation prompts when running system actions.

- Added a System actions toggle under Settings > General (`confirm_actions` in `settings.ini`, enabled by default) to optionally skip confirmation before restarting, shutting down, signing out or emptying the Recycle Bin.
- Takes effect immediately without restarting Gonavo; Lock and Sleep continue to run directly without confirmation.

### 简体中文

在设置中新增关闭系统操作确认弹窗的选项。

- 在“设置 > 常规”下新增“系统操作”开关（对应 `settings.ini` 中的 `confirm_actions`，默认开启），可选择在重启、关机、注销或清空回收站前跳过确认弹窗。
- 切换后立即生效，无需重启 Gonavo；锁屏和睡眠操作继续直接执行，不弹窗确认。

### 日本語

設定からシステムアクション実行時の確認ダイアログをオフにできるオプションを追加しました。

- 「設定 > 一般」にシステムアクションの確認切り替え（`settings.ini` の `confirm_actions`、既定でオン）を追加し、再起動、シャットダウン、サインアウト、ごみ箱を空にする前の確認を省略できるようになりました。
- 設定は Gonavo を再起動せず即座に反映されます。ロックとスリープは引き続き確認なしで即時実行されます。

### Русский

В настройках появилась возможность отключить подтверждение при запуске системных действий.

- В разделе Настройки > Общие добавлен переключатель системных действий (ключ `confirm_actions` в `settings.ini`, включен по умолчанию), позволяющий пропускать подтверждение перед перезагрузкой, выключением, выходом из системы и очисткой корзины.
- Изменение применяется сразу без перезапуска Gonavo; блокировка и сон по-прежнему выполняются без подтверждения.

### 한국어

설정에서 시스템 작업 실행 시 확인 창을 끌 수 있는 옵션을 추가했습니다.

- 설정 > 일반에 시스템 작업 확인 토글(`settings.ini`의 `confirm_actions`, 기본값 켜짐)을 추가해 다시 시작, 시스템 종료, 로그아웃 또는 휴지통 비우기 전 확인 창을 건너뛸 수 있습니다.
- Gonavo를 다시 시작하지 않아도 즉시 적용되며, 잠금과 절전은 기존처럼 확인 없이 바로 실행됩니다.

### Español

Se añadió una opción en Configuración para omitir la confirmación al ejecutar acciones del sistema.

- Se agregó un interruptor de Acciones del sistema en Configuración > General (`confirm_actions` en `settings.ini`, activado por defecto) para omitir la confirmación antes de reiniciar, apagar, cerrar sesión o vaciar la Papelera.
- El cambio se aplica al instante sin reiniciar Gonavo; Bloquear y Suspender siguen ejecutándose directamente sin confirmación.

### Français

Ajout d’une option dans les Paramètres pour désactiver la confirmation lors de l’exécution des actions système.

- Ajout d’un commutateur Actions système dans Paramètres > Général (`confirm_actions` dans `settings.ini`, activé par défaut) permettant d’ignorer la confirmation avant de redémarrer, d’éteindre, de se déconnecter ou de vider la corbeille.
- Le réglage s’applique immédiatement sans redémarrer Gonavo ; Verrouiller et Veille continuent de s’exécuter directement sans confirmation.

### Deutsch

In den Einstellungen lässt sich die Rückfrage vor Systemaktionen nun optional abschalten.

- Unter Einstellungen > Allgemein gibt es einen Schalter für Systemaktionen (`confirm_actions` in `settings.ini`, standardmäßig aktiviert), um die Bestätigung vor Neustart, Herunterfahren, Abmelden oder dem Leeren des Papierkorbs zu überspringen.
- Die Änderung wirkt sofort ohne Neustart von Gonavo; Sperren und Energie sparen werden weiterhin direkt ohne Rückfrage ausgeführt.

## v0.2.36

### Tiếng Việt

Thêm kéo thả tệp và thư mục trực tiếp từ kết quả tìm kiếm Gonavo sang các ứng dụng khác.

- Hỗ trợ kéo thả tệp và thư mục theo chuẩn Windows Shell OLE (kèm biểu tượng hoặc ảnh thu nhỏ của chính tệp đang kéo) trực tiếp sang File Explorer, trình duyệt, ứng dụng nhắn tin hoặc trình chỉnh sửa; bấm chuột bình thường vẫn mở mục đó như cũ.
- Tự động ẩn cửa sổ Gonavo ngay khi bắt đầu kéo để thả thẳng vào cửa sổ bên dưới, chỉ cho phép sao chép hoặc tạo lối tắt (không tự di chuyển tệp gốc), và hủy bất cứ lúc nào bằng phím `Esc` hoặc chuột phải.

### English

Added native drag-and-drop for files and folders directly from Gonavo search results into other apps.

- Drag any file or folder result using Windows Shell OLE (with the item's native icon or thumbnail drag image) straight into File Explorer, browsers, chat apps or editors; a normal click still opens the item as before.
- Automatically hides Gonavo the moment a drag starts so you can drop onto windows underneath, restricts drops to copy or link (never moving the original file out from under you), and cancels cleanly with `Esc` or right-click.

### 简体中文

新增直接从 Gonavo 搜索结果拖放文件与文件夹到其他应用的功能。

- 支持按 Windows Shell OLE 标准拖放文件或文件夹（附带项目本身的图标或缩略图拖拽预览）到文件资源管理器、浏览器、聊天软件或编辑器；普通点击仍像以前一样直接打开。
- 开始拖动时立即自动隐藏 Gonavo 窗口以便直接投放到下方窗口，仅允许复制或创建快捷方式（不会误移原文件），并可随时按 `Esc` 或右键取消。

### 日本語

Gonavo の検索結果からファイルやフォルダーを他のアプリへ直接ドラッグ＆ドロップできるようになりました。

- Windows Shell OLE 標準のドラッグ＆ドロップ（対象ファイル・フォルダーのアイコンやサムネイル付き）に対応し、エクスプローラー、ブラウザー、チャットアプリ、エディターへそのまま渡せます。通常のクリックはこれまで通り項目を開きます。
- ドラッグ開始と同時に Gonavo を自動で隠して背後のウィンドウへすぐドロップでき、コピーとリンクのみを許可して元ファイルの誤移動を防ぎます。`Esc` または右クリックでいつでもキャンセルできます。

### Русский

Добавлено перетаскивание файлов и папок прямо из результатов поиска Gonavo в другие приложения.

- Поддерживается перетаскивание файлов и папок по стандарту Windows Shell OLE (с родным значком или эскизом элемента) напрямую в Проводник, браузеры, мессенджеры и редакторы; обычный клик по-прежнему открывает элемент.
- При начале перетаскивания окно Gonavo сразу скрывается, открывая доступ к окнам под ним; разрешены только копирование и создание ярлыка (без случайного перемещения исходного файла), а отменить действие можно клавишей `Esc` или правой кнопкой мыши.

### 한국어

Gonavo 검색 결과에서 파일과 폴더를 다른 앱으로 바로 끌어다 놓을 수 있습니다.

- Windows Shell OLE 표준 드래그 앤 드롭(파일 및 폴더의 기본 아이콘·미리보기 포함)으로 파일 탐색기, 브라우저, 메신저, 편집기에 바로 첨부하거나 복사할 수 있으며, 일반 클릭은 기존처럼 항목을 엽니다.
- 드래그가 시작되면 Gonavo 창이 즉시 숨겨져 아래 창에 바로 놓을 수 있고, 복사와 링크만 허용해 원본 파일이 실수로 이동되는 일을 방지합니다. `Esc` 또는 오른쪽 클릭으로 언제든 취소할 수 있습니다.

### Español

Ahora puedes arrastrar y soltar archivos y carpetas directamente desde los resultados de Gonavo hacia otras aplicaciones.

- Admite arrastrar y soltar nativo de Windows Shell OLE (con el icono o miniatura real del elemento) hacia el Explorador de archivos, navegadores, aplicaciones de chat o editores; un clic normal sigue abriendo el elemento como siempre.
- Oculta Gonavo automáticamente al empezar a arrastrar para soltar directamente sobre las ventanas de debajo, limita la acción a copiar o crear acceso directo (sin mover el archivo original) y permite cancelar en cualquier momento con `Esc` o clic derecho.

### Français

Ajout du glisser-déposer de fichiers et de dossiers directement depuis les résultats Gonavo vers d'autres applications.

- Prend en charge le glisser-déposer natif Windows Shell OLE (avec l'icône ou la miniature réelle de l'élément) vers l'Explorateur de fichiers, les navigateurs, les messageries ou les éditeurs ; un simple clic ouvre toujours l'élément comme avant.
- Masque automatiquement Gonavo dès le début du glissement pour déposer directement sur les fenêtres en dessous, limite l'action à la copie ou au raccourci (sans déplacer le fichier d'origine) et s'annule à tout moment avec `Echap` ou un clic droit.

### Deutsch

Dateien und Ordner lassen sich jetzt direkt aus den Gonavo-Suchergebnissen per Drag-and-Drop in andere Apps ziehen.

- Unterstützt natives Windows-Shell-OLE-Drag-and-Drop (mit dem echten Symbol oder Vorschaubild des Elements) direkt in den Explorer, Browser, Messenger oder Editoren; ein normaler Klick öffnet das Element wie gewohnt.
- Blendet Gonavo beim Start des Ziehens sofort automatisch aus, damit direkt auf darunterliegende Fenster abgelegt werden kann, beschränkt Vorgänge sicher auf Kopieren oder Verknüpfen (ohne Originaldateien zu verschieben) und lässt sich jederzeit mit `Esc` oder Rechtsklick abbrechen.

## v0.2.35

### Tiếng Việt

Tối ưu sâu thuật toán cập nhật chỉ mục tăng dần, tìm mờ, tính dung lượng thư mục và duyệt nội dung `in:`.

- Chuyển `SearchIndex::update` sang cập nhật tăng dần O(Δ) theo từng mục vừa đổi (kèm tự nén bộ đệm tên) thay vì gập và sắp xếp lại toàn bộ vùng thay đổi trên mỗi thay đổi tệp, giữ độ trễ ổn định dưới 1 micro giây ngay cả sau nhiều giờ chạy nền.
- Tăng tốc tìm mờ (`fuzzy_ids`) và quét xếp hạng nhờ tìm trước ký tự hiếm nhất bằng SIMD, trì hoãn tra vị trí dòng (`locate`) đến khi khớp chuỗi con, và cắt tỉa sớm theo cận trên điểm số trước khi chạy quy hoạch động, giảm khoảng 2,5 đến 3 lần độ trễ p95/p99 trên 1 triệu mục.
- Nén thư mục hoạt động theo phạm vi, gom cache `(id, bytes)` và tự động chạy đa luồng cho `folder_sizes` trên phạm vi nhỏ; đặt trước dung lượng bộ nhớ khi quét MFT khởi động, giữ cache tay cầm thư mục trong kiểm tra quyền hiển thị và dùng `file_type()` không gọi thêm syscall khi duyệt tệp `in:`.

### English

Deeper algorithmic optimizations for incremental index updates, fuzzy search, folder-size aggregation and `in:` content traversal.

- Replaced full delta refold-and-sort in `SearchIndex::update` with O(Δ) incremental slot updates and automatic buffer compaction, cutting single-file update time to under 1 microsecond even after thousands of accumulated live changes.
- Accelerated fuzzy search (`fuzzy_ids`) and ranked scanning by anchoring SIMD `memchr` on the rarest query byte, deferring `locate` until subsequence matching succeeds, and pruning candidates with an exact score upper bound before DP scoring, cutting 1M-item p95/p99 latency by roughly 2.5x to 3x.
- Added scope-compacted active directories, cache-line-packed `(id, bytes)` accumulation, and scoped parallel execution in `folder_sizes`; pre-reserved MFT catalog capacity at startup, cached leaf directory handles during visibility checks, and switched `in:` directory walks to zero-stat `file_type()`.

### 简体中文

深度优化增量索引更新、模糊搜索、文件夹大小统计与 `in:` 内容遍历算法。

- 将 `SearchIndex::update` 改为按变更条目的 O(Δ) 增量更新并自动压缩缓冲区，不再在每次文件变动时重排全部增量区，即使长时间运行累积上万条变更，单次更新仍低于 1 微秒。
- 模糊搜索改用最稀有字节优先的 SIMD 扫描、延迟行号定位以及动态规划前的分数上界剪枝，使百万级索引的 p95/p99 尾延迟降低约 2.5 至 3 倍。
- 在 `folder_sizes` 中压缩作用域内活跃目录、紧凑排布 `(id, bytes)` 并对局部范围启用多线程；启动扫描 MFT 时预分配容量，缓存权限检查中的目录句柄，并将 `in:` 遍历改为零额外系统调用的 `file_type()`。

### 日本語

差分インデックス更新、ファジー検索、フォルダー容量集計、および `in:` 内容走査のアルゴリズムをさらに最適化しました。

- `SearchIndex::update` を全差分再ソート方式から変更分のみの O(Δ) 差分更新と自動圧縮へ変更し、長時間稼働で変更が蓄積しても 1 件あたりの更新を 1 マイクロ秒未満に抑えました。
- ファジー検索で最も出現頻度の低いバイトを起点とする SIMD 検索、行番号解決の遅延実行、および DP 計算前のスコア上限枝刈りを導入し、100 万件規模の p95/p99 レイテンシを約 2.5〜3 倍短縮しました。
- `folder_sizes` のスコープ圧縮・キャッシュ最適化・小規模並列化、MFT 起動スキャン時の容量事前確保、可視性チェックでのディレクトリハンドル再利用、`in:` 走査の `file_type()` 化を実施しました。

### Русский

Углублена алгоритмическая оптимизация инкрементального обновления индекса, нечёткого поиска, подсчёта размеров папок и обхода `in:`.

- `SearchIndex::update` переведён с полной пересортировки дельты на инкрементальное обновление O(Δ) с автосжатием буфера: обновление одного файла занимает меньше 1 микросекунды даже при тысячах накопленных изменений.
- Нечёткий поиск ускорен за счёт SIMD-поиска по самому редкому байту, отложенного `locate` и отсечения по верхней границе оценки до DP, что сократило задержки p95/p99 на 1 млн записей в 2,5-3 раза.
- Добавлены сжатие активных папок по области, плотная упаковка `(id, bytes)` и параллельный расчёт `folder_sizes` для небольших поддеревьев, предвыделение памяти при чтении MFT, кэширование дескрипторов папок при проверке доступа и `file_type()` в обходе `in:`.

### 한국어

증분 인덱스 갱신, 퍼지 검색, 폴더 용량 집계 및 `in:` 내용 탐색 알고리즘을 한층 더 최적화했습니다.

- `SearchIndex::update`를 전체 델타 재정렬에서 변경 항목만 처리하는 O(Δ) 증분 갱신과 자동 압축 방식으로 바꿔 수만 건의 변경이 쌓인 상태에서도 단일 파일 갱신이 1마이크로초 미만으로 유지됩니다.
- 퍼지 검색에 가장 희귀한 바이트 기준 SIMD 탐색, 지연 `locate`, DP 계산 전 점수 상한 가지치기를 적용해 100만 항목 기준 p95/p99 지연을 약 2.5~3배 단축했습니다.
- `folder_sizes`의 범위 압축·캐시 최적화·소규모 병렬화, MFT 초기 스캔 시 메모리 사전 예약, 접근 권한 확인 시 폴더 핸들 캐싱, `in:` 탐색의 `file_type()` 전환을 적용했습니다.

### Español

Optimizaciones algorítmicas más profundas para actualizaciones incrementales del índice, búsqueda difusa, cálculo de carpetas y recorrido de `in:`.

- `SearchIndex::update` ahora aplica actualizaciones incrementales O(Δ) con compactación automática en lugar de reordenar todo el delta en cada cambio, manteniendo cada actualización por debajo de 1 microsegundo tras miles de eventos acumulados.
- Se aceleró la búsqueda difusa con SIMD centrado en el byte menos frecuente, `locate` diferido y poda por cota superior antes del cálculo DP, reduciendo la latencia p95/p99 en 1 millón de elementos entre 2,5 y 3 veces.
- Se añadieron compactación de carpetas activas por ámbito, empaquetado `(id, bytes)` y paralelismo acotado en `folder_sizes`, reserva previa al escanear la MFT, caché de identificadores de carpetas al verificar permisos y `file_type()` sin llamadas extra en `in:`.

### Français

Optimisations algorithmiques approfondies des mises à jour incrémentales de l'index, de la recherche floue, du calcul de taille des dossiers et du parcours `in:`.

- `SearchIndex::update` passe à une mise à jour incrémentale O(Δ) avec compactage automatique au lieu de trier tout le delta à chaque modification, maintenant chaque mise à jour sous la microseconde même après des milliers de changements.
- La recherche floue a été accélérée grâce à un filtrage SIMD sur l'octet le plus rare, un `locate` différé et un élagage par borne supérieure avant le calcul DP, divisant par 2,5 à 3 la latence p95/p99 sur 1 million d'entrées.
- Compactage des dossiers actifs par portée, regroupement cache `(id, bytes)` et parallélisme ciblé dans `folder_sizes`, pré-allocation au scan MFT, mise en cache des descripteurs de dossiers lors du contrôle d'accès et `file_type()` sans appel système superflu dans `in:`.

### Deutsch

Tiefere algorithmische Optimierungen für inkrementelle Index-Updates, unscharfe Suche, Ordnergrößen und `in:`-Inhaltsscans.

- `SearchIndex::update` nutzt nun inkrementelle O(Δ)-Updates mit automatischer Pufferkompaktierung statt das gesamte Delta bei jeder Dateiänderung neu zu sortieren, sodass einzelne Updates auch nach tausenden Änderungen unter 1 Mikrosekunde bleiben.
- Die unscharfe Suche wurde durch SIMD-Suche nach dem seltensten Byte, verzögertes `locate` und eine obere Bewertungsschranke vor der DP-Berechnung beschleunigt, was p95/p99-Latenzen bei 1 Million Einträgen etwa um das 2,5- bis 3-Fache senkt.
- Aktive Ordnerkompaktierung nach Bereich, cachefreundliches `(id, bytes)`-Layout und gezielte Parallelisierung in `folder_sizes`, Vorabreservierung beim MFT-Scan, Caching von Ordner-Handles bei Sichtbarkeitsprüfungen sowie `file_type()` ohne zusätzliche Systemaufrufe in `in:`.

## v0.2.34

### Tiếng Việt

Tối ưu sâu mức tiêu thụ RAM, bộ nhớ đỉnh khi dựng chỉ mục và tốc độ các lệnh dọn dung lượng trên `gonavo q`.

- Nén mảng dung lượng tệp từ 64 bit xuống 32 bit kèm bảng phụ riêng cho tệp từ 4 GiB trở lên (giữ nguyên độ chính xác từng byte), giải phóng sớm các bảng tạm khi sắp xếp lại chỉ mục và gọi `IDXGIDevice3::Trim` khi cửa sổ phóng khởi chạy đang ẩn để giảm RAM và bộ nhớ GPU nhàn rỗi.
- Tăng tốc mạnh `folder_sizes`, `--sort size`, `--sort modified`, `--max-depth` và các lệnh lọc theo thư mục (`--in`, `--exclude`, `--no-nested`) nhờ bộ đệm bit phẳng gọn trong cache CPU, quét phân pha chống trường hợp xấu nhất và bỏ qua tính dung lượng thư mục khi truy vấn chỉ trả về tệp.
- Giảm cấp phát bộ nhớ tạm trong quá trình đọc MFT, nạp chỉ mục từ đĩa và đọc nhật ký USN (dùng vùng đệm stack 16 KiB trước khi mở rộng khi có thay đổi nhỏ).

### English

Lower RAM footprint, smaller relayout memory peaks, and much faster disk-cleanup queries in `gonavo q`.

- Compacted per-file sizes from 64-bit to 32-bit storage with an overflow map for files of 4 GiB and above (preserving byte-exact 64-bit sizes), released dead index tables earlier during relayout to cut peak heap usage, and added `IDXGIDevice3::Trim` when the launcher is idle and hidden.
- Accelerated `folder_sizes`, `--sort size`, `--sort modified`, `--max-depth`, and scoped/exclusion filters (`--in`, `--exclude`, `--no-nested`) using flat cache-friendly bitset caches, phased top-K scanning immune to sorted worst cases, and skipping folder-size aggregation when results contain no folders.
- Removed per-record heap allocations during MFT scanning and snapshot loading, and switched incremental USN journal reads to a 16 KiB stack buffer before allocating larger buffers for bursts.

### 简体中文

进一步降低常驻内存与重建索引时的峰值内存占用，并大幅提升 `gonavo q` 磁盘清理查询速度。

- 将文件大小数组从 64 位压缩为 32 位，并为 4 GiB 及以上大文件保留独立溢出表（保持逐字节精确），在索引重排前提前释放旧表以降低内存峰值，并在启动器隐藏空闲时调用 `IDXGIDevice3::Trim` 释放 GPU 缓存。
- 通过面向缓存的扁平位图缓存、抗最坏顺序退化的分阶段 Top-K 扫描，以及在结果不含文件夹时跳过文件夹大小汇总，大幅加速 `folder_sizes`、`--sort size`、`--sort modified`、`--max-depth` 与 `--in`/`--exclude`/`--no-nested` 过滤。
- 消除 MFT 扫描和磁盘快照加载期间逐条记录的堆内存分配，USN 日志增量刷新优先使用 16 KiB 栈缓冲区，仅在批量变更时按需扩展。

### 日本語

常駐メモリとインデックス再構築時のピークメモリを削減し、`gonavo q` の容量整理クエリを大幅に高速化しました。

- ファイルサイズ配列を 64 ビットから 32 ビットへ圧縮しつつ 4 GiB 以上のファイル用オーバーフロー表を併用（バイト単位の精度を維持）、再配置時に不要なテーブルを早期解放してピークメモリを削減し、ランチャー非表示待機時に `IDXGIDevice3::Trim` を呼び出すようにしました。
- キャッシュ効率の高いフラットなビット配列キャッシュ、最悪順序に強いフェーズ分割 Top-K スキャン、および結果にフォルダーが含まれない場合のフォルダー容量集計スキップにより、`folder_sizes`・`--sort size`・`--sort modified`・`--max-depth`・`--in`/`--exclude`/`--no-nested` を高速化しました。
- MFT スキャンおよびスナップショット読込時のレコード単位のヒープ割り当てを削減し、USN ジャーナルの増分読取ではまず 16 KiB のスタックバッファーを使うようにしました。

### Русский

Снижен расход постоянной и пиковой оперативной памяти, а также существенно ускорены запросы анализа диска в `gonavo q`.

- Массив размеров файлов сжат с 64 до 32 бит с отдельной таблицей для файлов от 4 ГиБ и выше (с сохранением точности до байта), старые таблицы освобождаются раньше при перестроении индекса для снижения пикового ОЗУ, а скрытый лаунчер в простое вызывает `IDXGIDevice3::Trim`.
- Ускорены `folder_sizes`, `--sort size`, `--sort modified`, `--max-depth` и фильтры области (`--in`, `--exclude`, `--no-nested`) за счёт плоских битовых кэшей в кэше CPU, пофазного поиска Top-K и пропуска расчёта размеров папок, когда в результатах нет папок.
- Устранены мелкие выделения памяти на каждую запись при сканировании MFT и загрузке снимка с диска, а инкрементальное чтение журнала USN сначала использует стековый буфер 16 КиБ.

### 한국어

상주 메모리와 인덱스 재정렬 시 최대 메모리 사용량을 줄이고 `gonavo q` 디스크 정리 쿼리 속도를 크게 높였습니다.

- 파일 크기 배열을 64비트에서 32비트로 압축하고 4 GiB 이상 대용량 파일은 별도 맵에 정확히 보관하며, 재정렬 시작 시 불필요한 테이블을 먼저 해제하고 런처가 숨겨진 유휴 상태일 때 `IDXGIDevice3::Trim`을 호출합니다.
- 캐시 친화적인 평면 비트셋 캐시, 최악 정렬 순서에도 흔들리지 않는 단계별 Top-K 스캔, 결과에 폴더가 없을 때 폴더 크기 합산 생략을 적용해 `folder_sizes`, `--sort size`, `--sort modified`, `--max-depth`, `--in`/`--exclude`/`--no-nested` 성능을 개선했습니다.
- MFT 스캔과 스냅샷 로드 시 레코드별 힙 할당을 제거하고, USN 저널 증분 읽기에서 16 KiB 스택 버퍼를 우선 사용하도록 바꿨습니다.

### Español

Menor consumo de RAM permanente y picos de memoria más bajos, junto con consultas de limpieza de disco mucho más rápidas en `gonavo q`.

- Se compactaron los tamaños de archivo de 64 a 32 bits con una tabla auxiliar para archivos de 4 GiB o más (manteniendo precisión exacta por byte), se liberan antes las tablas antiguas al reordenar el índice y se llama a `IDXGIDevice3::Trim` cuando el lanzador permanece oculto e inactivo.
- Se aceleraron `folder_sizes`, `--sort size`, `--sort modified`, `--max-depth` y los filtros `--in`, `--exclude` y `--no-nested` mediante cachés planos de bits, escaneo Top-K por fases resistente al peor caso y omisión del cálculo de carpetas cuando no hay carpetas en los resultados.
- Se eliminaron asignaciones de memoria por registro al leer la MFT y cargar instantáneas, y las lecturas incrementales del diario USN usan primero un búfer de pila de 16 KiB.

### Français

Consommation de RAM réduite, pics mémoire abaissés lors de la réorganisation et requêtes de nettoyage disque nettement plus rapides dans `gonavo q`.

- Compression des tailles de fichiers de 64 à 32 bits avec table de débordement pour les fichiers de 4 Gio et plus (précision exacte à l'octet), libération anticipée des anciennes tables pendant la réorganisation de l'index et appel à `IDXGIDevice3::Trim` lorsque le lanceur est masqué et inactif.
- Accélération de `folder_sizes`, `--sort size`, `--sort modified`, `--max-depth` et des filtres `--in`, `--exclude`, `--no-nested` grâce à des caches plats en bits, un balayage Top-K par phases insensible au pire cas et l'omission du calcul des dossiers lorsque les résultats ne contiennent aucun dossier.
- Suppression des allocations mémoire par entrée lors du scan MFT et du chargement d'instantanés, et utilisation prioritaire d'un tampon de pile de 16 Kio pour les lectures incrémentales du journal USN.

### Deutsch

Geringerer RAM-Verbrauch, niedrigere Arbeitsspeicherspitzen beim Neuaufbau und deutlich schnellere Speicheranalyse-Abfragen in `gonavo q`.

- Dateigrößen wurden von 64 auf 32 Bit komprimiert, ergänzt durch eine Überlauftabelle für Dateien ab 4 GiB (bytegenaue 64-Bit-Werte bleiben erhalten); alte Indextabellen werden beim Neuordnen früher freigegeben und der ausgeblendete Launcher ruft im Leerlauf `IDXGIDevice3::Trim` auf.
- `folder_sizes`, `--sort size`, `--sort modified`, `--max-depth` sowie `--in`, `--exclude` und `--no-nested` wurden durch cachefreundliche flache Bit-Caches, phasenweises Top-K-Scannen ohne Worst-Case-Einbruch und das Überspringen der Ordnergrößenberechnung bei reinen Dateitreffern beschleunigt.
- Heap-Allokationen pro Eintrag beim MFT-Scan und Laden von Snapshots wurden entfernt; inkrementelle USN-Journal-Lesevorgänge nutzen zunächst einen 16-KiB-Stackpuffer.

## v0.2.33

### Tiếng Việt

Lệnh dòng lệnh `gonavo q` giờ hỗ trợ xếp hạng và lọc theo dung lượng, tổng dung lượng thư mục, khớp chính xác tên, ngày sửa và loại trừ thư mục.

- Đọc dung lượng tệp và thời gian sửa đổi trực tiếp từ bảng MFT của NTFS (kèm cập nhật lười qua nhật ký USN để giữ nguyên tốc độ gõ `Alt+Space`), cho phép dùng `--sort size|modified`, `--reverse`, `--min-size`, `--max-size`, `--older-than` và `--newer-than` ngay cả khi không nhập tên hay đuôi tệp.
- Tính tổng dung lượng đệ quy của từng thư mục theo yêu cầu (khử đếm trùng liên kết cứng, không tốn thêm RAM thường trực), trả thẳng trong trường `size` của `--json` và hỗ trợ `--max-depth <N>` để soi dung lượng từng tầng thư mục.
- Thêm `--exact` để khớp chính xác trọn tên, `--no-nested` để bỏ các thư mục lồng trùng khớp bên trong (như `node_modules`) và `--exclude <thư mục>` (lặp lại được) để loại trừ thư mục khỏi kết quả, khỏi tổng dung lượng và cả khi tìm nội dung `in:`.

### English

Command-line search with `gonavo q` now supports size and date sorting/filtering, recursive folder sizes, exact name matching, nested-match pruning and folder exclusions.

- Reads file sizes and modification timestamps directly from the NTFS Master File Table (with lazy USN updates so `Alt+Space` latency stays unaffected), enabling `--sort size|modified`, `--reverse`, `--min-size`, `--max-size`, `--older-than` and `--newer-than` even without typing a filename or extension.
- Computes recursive folder totals on demand (deduplicating hard links with zero permanent RAM overhead), outputs them in the `--json` `size` field, and adds `--max-depth <N>` to inspect folder sizes level by level.
- Added `--exact` for exact full-name matching, `--no-nested` to skip matches nested inside another matched folder (such as `node_modules`), and repeatable `--exclude <dir>` to skip folders from results, folder totals and `in:` content searches.

### 简体中文

命令行搜索 `gonavo q` 现已支持按大小和修改日期排序筛选、计算文件夹总大小、精确名称匹配、跳过嵌套重复目录以及排除指定文件夹。

- 直接从 NTFS 主文件表读取文件大小和修改时间（配合 USN 日志按需同步，不影响 `Alt+Space` 搜索速度），无需输入文件名或扩展名即可使用 `--sort size|modified`、`--reverse`、`--min-size`、`--max-size`、`--older-than` 和 `--newer-than`。
- 按需递归汇总每个文件夹的总大小（自动去重硬链接，不增加常驻内存占用），在 `--json` 的 `size` 字段中直接返回，并新增 `--max-depth <N>` 按目录层级查看占用空间。
- 新增 `--exact` 精确匹配完整名称、`--no-nested` 跳过已匹配目录内的嵌套重复项（如 `node_modules`），以及可重复使用的 `--exclude <目录>` 选项，从结果、目录汇总和 `in:` 内容搜索中排除指定目录。

### 日本語

コマンド ライン検索 `gonavo q` が、サイズや更新日時での並び替え・絞り込み、フォルダーの合計サイズ計算、完全一致検索、ネスト除外、フォルダー除外に対応しました。

- NTFS の MFT からファイル サイズと更新日時を直接読み取り（USN ジャーナルによる遅延更新で `Alt+Space` の応答速度を維持）、ファイル名や拡張子を指定しなくても `--sort size|modified`、`--reverse`、`--min-size`、`--max-size`、`--older-than`、`--newer-than` を利用できます。
- フォルダーごとの再帰合計サイズを要求時に計算し（ハードリンクの重複を除外、常駐メモリ増加なし）、`--json` の `size` に出力するほか、`--max-depth <N>` で階層ごとの容量確認にも対応しました。
- 名称の完全一致を行う `--exact`、一致したフォルダー内の入れ子結果を省く `--no-nested`（`node_modules` などに有効）、複数指定できる `--exclude <フォルダー>`（検索結果・フォルダー合計・`in:` 内容検索から除外）を追加しました。

### Русский

Поиск из командной строки `gonavo q` теперь поддерживает сортировку и фильтрацию по размеру и дате изменения, подсчёт суммарного размера папок, точное совпадение имени, пропуск вложенных совпадений и исключение папок.

- Размеры файлов и время последнего изменения считываются напрямую из таблицы MFT NTFS (с отложенным обновлением по журналу USN, чтобы скорость `Alt+Space` не снижалась), позволяя использовать `--sort size|modified`, `--reverse`, `--min-size`, `--max-size`, `--older-than` и `--newer-than` даже без указания имени или расширения.
- Рекурсивный размер папок вычисляется по запросу (с учётом жёстких ссылок без двойного подсчёта и без дополнительного расхода постоянной ОЗУ), возвращается в поле `size` вывода `--json`, а `--max-depth <N>` позволяет просматривать объём папок по уровням.
- Добавлены `--exact` для точного совпадения полного имени, `--no-nested` для пропуска совпадений внутри уже найденной папки (например `node_modules`) и повторяемый `--exclude <папка>` для исключения папок из результатов, сумм размеров и поиска по содержимому `in:`.

### 한국어

명령줄 검색 `gonavo q`가 크기 및 수정 날짜 정렬·필터링, 폴더 총 용량 계산, 정확한 이름 일치, 중첩 결과 제외, 폴더 제외 기능을 지원합니다.

- NTFS MFT에서 파일 크기와 수정 시간을 직접 읽어오고(USN 저널 기반 지연 동기화로 `Alt+Space` 속도를 유지), 파일 이름이나 확장자를 입력하지 않아도 `--sort size|modified`, `--reverse`, `--min-size`, `--max-size`, `--older-than`, `--newer-than`을 사용할 수 있습니다.
- 요청 시 폴더별 재귀 총 용량을 계산해(하드 링크 중복 제거, 상주 메모리 추가 부담 없음) `--json`의 `size` 필드로 반환하며, `--max-depth <N>`으로 깊이별 폴더 크기를 확인할 수 있습니다.
- 전체 이름과 정확히 일치하는 항목만 찾는 `--exact`, 이미 일치한 폴더 안의 중첩 항목(`node_modules` 등)을 건너뛰는 `--no-nested`, 결과·폴더 합계·`in:` 내용 검색에서 지정 폴더를 제외하는 반복 가능한 `--exclude <폴더>`를 추가했습니다.

### Español

La búsqueda por línea de comandos `gonavo q` ahora permite ordenar y filtrar por tamaño o fecha, calcular el tamaño total de carpetas, buscar coincidencias exactas de nombre, omitir carpetas anidadas y excluir directorios.

- Lee los tamaños de archivo y las fechas de modificación directamente de la tabla MFT de NTFS (con actualización diferida mediante el registro USN para no afectar la velocidad de `Alt+Space`), permitiendo usar `--sort size|modified`, `--reverse`, `--min-size`, `--max-size`, `--older-than` y `--newer-than` incluso sin escribir un nombre ni una extensión.
- Calcula bajo demanda el tamaño recursivo total de cada carpeta (sin contar dos veces enlaces duros y sin ocupar RAM permanente), lo incluye en el campo `size` de `--json` y añade `--max-depth <N>` para revisar el espacio por niveles.
- Se añadieron `--exact` para coincidir con el nombre completo exacto, `--no-nested` para omitir resultados dentro de otra carpeta coincidente (como `node_modules`) y `--exclude <carpeta>` (repetible) para excluir carpetas de los resultados, de los totales y de la búsqueda de contenido `in:`.

### Français

La recherche en ligne de commande `gonavo q` prend désormais en charge le tri et le filtrage par taille ou date, le calcul de la taille totale des dossiers, la correspondance exacte, l'exclusion des doublons imbriqués et l'exclusion de dossiers.

- Lit la taille des fichiers et la date de modification directement depuis la table MFT NTFS (avec mise à jour différée via le journal USN pour préserver la réactivité d'`Alt+Space`), permettant d'utiliser `--sort size|modified`, `--reverse`, `--min-size`, `--max-size`, `--older-than` et `--newer-than` même sans saisir de nom ni d'extension.
- Calcule à la demande la taille récursive totale des dossiers (sans double comptage des liens physiques et sans surcoût permanent en RAM), l'affiche dans le champ `size` de `--json` et ajoute `--max-depth <N>` pour explorer l'espace par niveau.
- Ajout de `--exact` pour correspondre exactement au nom complet, de `--no-nested` pour ignorer les résultats imbriqués dans un autre dossier correspondant (comme `node_modules`) et de `--exclude <dossier>` (répétable) pour exclure des dossiers des résultats, des totaux et de la recherche de contenu `in:`.

### Deutsch

Die Befehlszeilensuche `gonavo q` unterstützt jetzt Sortierung und Filterung nach Größe und Änderungsdatum, rekursive Ordnergrößen, exakte Namenssuche, das Ausblenden verschachtelter Treffer und das Ausschließen von Ordnern.

- Liest Dateigrößen und Änderungszeiten direkt aus der NTFS-MFT (mit verzögerter Aktualisierung über das USN-Journal, damit `Alt+Space` genauso schnell bleibt) und ermöglicht `--sort size|modified`, `--reverse`, `--min-size`, `--max-size`, `--older-than` und `--newer-than` auch ohne Dateinamen oder Erweiterung.
- Berechnet rekursive Gesamtgrößen für Ordner bei Bedarf (ohne Doppelzählung von Hardlinks und ohne dauerhaften RAM-Mehrverbrauch), gibt sie im Feld `size` von `--json` aus und ergänzt `--max-depth <N>` für eine ebenenweise Speicheranalyse.
- Neu sind `--exact` für exakte vollständige Namensübereinstimmung, `--no-nested` zum Überspringen verschachtelter Treffer in bereits passenden Ordnern (wie `node_modules`) sowie das mehrfach nutzbare `--exclude <Ordner>` für Ergebnisse, Ordnersummen und die Inhaltssuche `in:`.

## v0.2.32

### Tiếng Việt

`Ctrl+C` giờ luôn sao chép tệp hoặc thư mục đang chọn ngay cả khi mở lại cửa sổ với từ khóa cũ.

- Sửa lỗi khiến `Ctrl+C` sao chép chữ trong ô tìm kiếm thay vì sao chép tệp hoặc thư mục đang chọn sau khi mở lại Gonavo bằng phím tắt (khi ô tìm tự bôi đen sẵn từ khóa cũ).
- Khi di chuyển trong danh sách kết quả bằng phím mũi tên lên xuống, vùng bôi đen trong ô tìm kiếm được bỏ để `Ctrl+C` sao chép đúng mục đang chọn. Việc chủ động bôi đen chữ trong ô tìm rồi bấm `Ctrl+C` vẫn sao chép văn bản như trước.

### English

`Ctrl+C` now copies the selected file or folder reliably even after reopening Gonavo with an earlier query still in the box.

- Fixed `Ctrl+C` copying the search text instead of the selected file or folder after reopening Gonavo, when the previous query is automatically highlighted in the search box.
- Moving through results with the Up and Down arrow keys now clears any text selection in the search box so `Ctrl+C` copies the highlighted result. Explicitly selecting text in the search box and pressing `Ctrl+C` still copies that text.

### 简体中文

重新打开 Gonavo 且搜索框保留上次关键词时，`Ctrl+C` 现在也能稳定复制选中的文件或文件夹。

- 修复了重新打开 Gonavo 时搜索框自动全选旧关键词，导致按 `Ctrl+C` 复制搜索文字而不是选中文件或文件夹的问题。
- 使用上下方向键在结果列表中移动时会取消搜索框中的文字选中状态，确保 `Ctrl+C` 复制当前选中的项目；在搜索框中手动选中文字后按 `Ctrl+C` 仍会复制所选文字。

### 日本語

以前の検索語句が残ったまま Gonavo を再度開いた場合でも、`Ctrl+C` で選択中のファイルやフォルダーを確実にコピーできるようになりました。

- Gonavo を再度開いたときに前回の検索語句が自動選択されることで、`Ctrl+C` がファイルやフォルダーではなく検索テキストをコピーしてしまう不具合を修正しました。
- 上下キーで検索結果を移動すると検索ボックス内の選択が解除され、`Ctrl+C` で選択中の項目がコピーされます。検索ボックス内で手動で文字を選択して `Ctrl+C` を押した場合は従来どおりテキストをコピーします。

### Русский

`Ctrl+C` теперь надёжно копирует выбранный файл или папку даже после повторного открытия Gonavo с прежним запросом в строке поиска.

- Исправлена ошибка, из-за которой `Ctrl+C` копировал текст запроса вместо выбранного файла или папки после повторного открытия Gonavo, когда прежний запрос автоматически выделялся в поле поиска.
- Перемещение по результатам стрелками вверх и вниз теперь снимает выделение текста в строке поиска, чтобы `Ctrl+C` копировал выбранный элемент. При явном выделении текста в строке поиска `Ctrl+C` по-прежнему копирует этот текст.

### 한국어

이전 검색어가 남아 있는 상태로 Gonavo를 다시 열어도 이제 `Ctrl+C`가 선택한 파일이나 폴더를 안정적으로 복사합니다.

- Gonavo를 다시 열 때 이전 검색어가 자동으로 선택되어 `Ctrl+C`가 파일이나 폴더 대신 검색어를 복사하던 문제를 수정했습니다.
- 위아래 방향키로 결과 목록을 이동하면 검색창의 텍스트 선택이 해제되어 `Ctrl+C`가 선택한 항목을 복사합니다. 검색창에서 직접 텍스트를 선택한 뒤 `Ctrl+C`를 누르면 기존처럼 텍스트가 복사됩니다.

### Español

`Ctrl+C` ahora copia de forma fiable el archivo o la carpeta seleccionada incluso al volver a abrir Gonavo con una búsqueda anterior en el cuadro.

- Se corrigió el problema por el cual `Ctrl+C` copiaba el texto buscado en lugar del archivo o carpeta seleccionada al reabrir Gonavo con la consulta anterior resaltada automáticamente.
- Al moverse por los resultados con las flechas arriba y abajo se limpia la selección de texto en el cuadro de búsqueda para que `Ctrl+C` copie el elemento elegido. Si seleccionas texto manualmente en el cuadro y pulsas `Ctrl+C`, sigue copiando ese texto.

### Français

`Ctrl+C` copie désormais de manière fiable le fichier ou le dossier sélectionné, même après avoir rouvert Gonavo avec une recherche précédente dans le champ.

- Correction du cas où `Ctrl+C` copiait le texte saisi au lieu du fichier ou du dossier sélectionné après la réouverture de Gonavo, lorsque l'ancienne requête était automatiquement surlignée.
- Se déplacer dans les résultats avec les flèches haut et bas efface désormais la sélection dans le champ de recherche afin que `Ctrl+C` copie l'élément choisi. Sélectionner manuellement du texte dans le champ puis appuyer sur `Ctrl+C` continue de copier ce texte.

### Deutsch

`Ctrl+C` kopiert jetzt zuverlässig die ausgewählte Datei oder den ausgewählten Ordner, auch wenn Gonavo mit einer früheren Suche im Feld erneut geöffnet wird.

- Behoben, dass `Ctrl+C` nach dem erneuten Öffnen von Gonavo den automatisch markierten Suchtext statt der ausgewählten Datei oder des Ordners kopierte.
- Das Bewegen durch die Trefferliste mit den Pfeiltasten hebt nun eine Textmarkierung im Suchfeld auf, sodass `Ctrl+C` den markierten Treffer kopiert. Wer Text im Suchfeld gezielt markiert und `Ctrl+C` drückt, kopiert weiterhin diesen Text.

## v0.2.31

### Tiếng Việt

Tìm kiếm bằng dòng lệnh `gonavo q` giờ đầy đủ hơn và hỗ trợ khoanh vùng theo thư mục.

- Thêm tùy chọn `--in <thư mục>` (ví dụ `gonavo q --in . main.rs`) để chỉ tìm trong một thư mục cục bộ. Việc lọc diễn ra ngay trong dịch vụ lập chỉ mục nên không bỏ sót, và cũng hỗ trợ cả tìm nội dung với `in:`.
- Lệnh dòng lệnh có xếp hạng riêng thay vì dùng giới hạn của cửa sổ tìm kiếm: giữ đủ các bản trùng tên thay vì cắt ở mức 2, giữ lại đường dẫn trong thư mục kỹ thuật ở phía sau thay vì ẩn mất, lọc `--files`/`--folders` ngay từ dịch vụ và trả tối đa 1.000 mục mỗi ổ đĩa. Cửa sổ tìm kiếm giao diện vẫn giữ gọn như trước.

### English

Command-line search with `gonavo q` now returns fuller results and supports scoping to a folder.

- Added `--in <dir>` (for example `gonavo q --in . main.rs`) to limit a search to one local NTFS folder. Filtering runs inside the indexing service before applying the result limit so matches are not dropped, and `--in` also works with `in:` content queries.
- Command-line search now uses its own ranking instead of the search window's caps: duplicate filenames are no longer cut at two, technical folders are ranked after cleaner paths instead of hidden, `--files` and `--folders` filter on the service side, and limits go up to 1,000 results per drive. The search window stays unchanged.

### 简体中文

命令行搜索 `gonavo q` 现在返回更完整的结果，并支持限定搜索文件夹。

- 新增 `--in <目录>` 选项（例如 `gonavo q --in . main.rs`），可将搜索范围限定在单个本地 NTFS 文件夹内。筛选在索引服务中先于数量限制执行，不会漏掉匹配项，同时也支持 `in:` 内容搜索。
- 命令行搜索改用独立排序而不再套用搜索窗口的上限：同名文件不再只保留两条，技术目录排在常用路径之后而不再被隐藏，`--files` 与 `--folders` 在服务端直接筛选，每个驱动器最多可返回 1,000 条结果。搜索窗口界面保持不变。

### 日本語

コマンド ライン検索 `gonavo q` でより多くの結果を取得でき、フォルダーを指定した絞り込みにも対応しました。

- `--in <フォルダー>`（例: `gonavo q --in . main.rs`）を追加し、ローカルの NTFS フォルダー内に検索範囲を限定できるようになりました。件数制限の前にインデックス サービス側で絞り込むため取りこぼしがなく、`in:` による内容検索にも対応します。
- コマンド ライン検索に専用の並び替えを導入しました。同名ファイルが 2 件で打ち切られなくなり、技術用フォルダーも非表示にせず後方に表示され、`--files` と `--folders` はサービス側で絞り込まれます。ドライブごとに最大 1,000 件まで返せます。検索ウィンドウの動作は変わりません。

### Русский

Поиск из командной строки `gonavo q` теперь возвращает более полные результаты и поддерживает ограничение по папке.

- Добавлен параметр `--in <папка>` (например, `gonavo q --in . main.rs`) для поиска внутри одной локальной папки NTFS. Фильтрация выполняется в службе индексирования до ограничения по количеству, поэтому совпадения не теряются; `--in` также работает с поиском по содержимому `in:`.
- Для командной строки теперь используется собственное ранжирование вместо ограничений окна поиска: одноимённые файлы больше не обрезаются на двух копиях, служебные папки выводятся после основных путей, а не скрываются, `--files` и `--folders` фильтруются на стороне службы, а предел увеличен до 1 000 результатов на диск. Окно поиска работает как прежде.

### 한국어

명령줄 검색 `gonavo q`가 더 완전한 결과를 반환하며 폴더 범위 지정을 지원합니다.

- 하나의 로컬 NTFS 폴더 안에서만 찾도록 `--in <폴더>` 옵션(예: `gonavo q --in . main.rs`)을 추가했습니다. 결과 개수 제한 전에 인덱싱 서비스에서 직접 거르므로 누락이 없으며, `in:` 내용 검색에서도 함께 작동합니다.
- 명령줄 검색에 검색 창과 분리된 자체 순위 규칙을 적용했습니다. 같은 이름의 파일이 2개로 잘리지 않고, 기술 폴더도 숨기지 않고 일반 경로 뒤에 표시하며, `--files`와 `--folders`는 서비스 쪽에서 필터링하고 드라이브당 최대 1,000개까지 반환합니다. 검색 창 동작은 그대로입니다.

### Español

La búsqueda por línea de comandos `gonavo q` ahora ofrece resultados más completos y permite limitar la búsqueda a una carpeta.

- Se añadió `--in <carpeta>` (por ejemplo `gonavo q --in . main.rs`) para buscar solo dentro de una carpeta NTFS local. El filtrado se hace dentro del servicio de indexación antes de aplicar el límite para no perder coincidencias, y también funciona con búsquedas de contenido `in:`.
- La búsqueda por línea de comandos usa ahora su propia clasificación en lugar de los topes de la ventana de búsqueda: ya no recorta archivos con el mismo nombre a dos copias, muestra las carpetas técnicas detrás de las rutas principales en lugar de ocultarlas, aplica `--files` y `--folders` en el servicio y admite hasta 1.000 resultados por unidad. La ventana de búsqueda no cambia.

### Français

La recherche en ligne de commande `gonavo q` renvoie désormais des résultats plus complets et permet de cibler un dossier.

- Ajout de l'option `--in <dossier>` (par exemple `gonavo q --in . main.rs`) pour limiter la recherche à un dossier NTFS local. Le filtrage s'effectue dans le service d'indexation avant la limite de résultats afin de ne rien manquer, et fonctionne aussi avec la recherche de contenu `in:`.
- La ligne de commande utilise désormais son propre classement au lieu des limites de la fenêtre de recherche : les fichiers portant le même nom ne sont plus coupés à deux, les dossiers techniques sont placés après les chemins courants au lieu d'être masqués, `--files` et `--folders` sont filtrés côté service, et la limite monte jusqu'à 1 000 résultats par lecteur. La fenêtre de recherche reste inchangée.

### Deutsch

Die Befehlszeilensuche `gonavo q` liefert jetzt vollständigere Ergebnisse und unterstützt die Eingrenzung auf einen Ordner.

- Neue Option `--in <Ordner>` (zum Beispiel `gonavo q --in . main.rs`), um die Suche auf einen lokalen NTFS-Ordner zu beschränken. Die Filterung läuft bereits im Indexdienst vor dem Ergebnislimit, sodass nichts verloren geht, und funktioniert auch zusammen mit der Inhaltssuche `in:`.
- Die Befehlszeilensuche verwendet jetzt eine eigene Rangfolge statt der Grenzen des Suchfensters: gleichnamige Dateien werden nicht mehr bei zwei Treffern abgeschnitten, technische Ordner erscheinen nach regulären Pfaden statt ausgeblendet zu werden, `--files` und `--folders` filtern direkt im Dienst und pro Laufwerk sind bis zu 1.000 Treffer möglich. Das Suchfenster bleibt unverändert.

## v0.2.30

### Tiếng Việt

Cập nhật trong lúc Gonavo đang mở giờ đáng tin cậy hơn.

- Bộ cài chờ Gonavo và dịch vụ tìm kiếm dừng hẳn rồi mới thay tệp. Trước đây, khi Gonavo chưa kịp đóng, bộ cài có thể dừng giữa chừng và để Gonavo không tìm được gì cho tới khi khởi động lại Windows.
- Nếu việc cài vẫn bị hủy, chẳng hạn khi bấm Cancel, bộ cài bật lại dịch vụ tìm kiếm và mở lại Gonavo, nên Gonavo vẫn dùng được như trước.

### English

Updating while Gonavo is open is now more reliable.

- Setup now waits until Gonavo and its indexing service have fully stopped before replacing files. Before, when Gonavo did not close in time, Setup could stop halfway and leave Gonavo unable to search until Windows was restarted.
- If an installation is still cancelled, for example with the Cancel button, Setup restarts the indexing service and reopens Gonavo, so Gonavo keeps working as before.

### 简体中文

在 Gonavo 打开时更新现在更可靠。

- 安装程序现在会等 Gonavo 及其索引服务完全停止后再替换文件。以前如果 Gonavo 没能及时关闭，安装程序可能中途停止，导致 Gonavo 在重启 Windows 之前无法搜索。
- 如果安装仍被取消（例如点击 Cancel 按钮），安装程序会重新启动索引服务并重新打开 Gonavo，Gonavo 仍可照常使用。

### 日本語

Gonavo を開いたまま行う更新がより確実になりました。

- セットアップは Gonavo とインデックス サービスが完全に停止してからファイルを置き換えるようになりました。以前は Gonavo が時間内に終了しないとセットアップが途中で止まり、Windows を再起動するまで Gonavo で検索できなくなることがありました。
- Cancel ボタンなどでインストールが中止された場合も、セットアップはインデックス サービスを再開して Gonavo を開き直すため、これまでどおり Gonavo を使えます。

### Русский

Обновление при открытом Gonavo стало надёжнее.

- Установщик теперь ждёт, пока Gonavo и служба индексирования полностью остановятся, и только потом заменяет файлы. Раньше, если Gonavo не успевал закрыться, установка могла прерваться на полпути, и Gonavo не мог искать до перезагрузки Windows.
- Если установка всё же прервана, например кнопкой Cancel, установщик снова запускает службу индексирования и открывает Gonavo, так что Gonavo работает как прежде.

### 한국어

Gonavo가 열려 있을 때의 업데이트가 더 안정적입니다.

- 이제 설치 프로그램은 Gonavo와 인덱싱 서비스가 완전히 멈출 때까지 기다린 뒤 파일을 바꿉니다. 이전에는 Gonavo가 제때 종료되지 않으면 설치가 중간에 멈추고, Windows를 다시 시작할 때까지 Gonavo로 검색할 수 없는 경우가 있었습니다.
- Cancel 버튼 등으로 설치가 취소되더라도 설치 프로그램이 인덱싱 서비스를 다시 시작하고 Gonavo를 다시 열어 주므로 Gonavo를 계속 사용할 수 있습니다.

### Español

Actualizar mientras Gonavo está abierto ahora es más fiable.

- El instalador ahora espera a que Gonavo y su servicio de indexación se detengan por completo antes de reemplazar los archivos. Antes, si Gonavo no se cerraba a tiempo, la instalación podía detenerse a mitad y dejar Gonavo sin poder buscar hasta reiniciar Windows.
- Si la instalación se cancela de todos modos, por ejemplo con el botón Cancel, el instalador vuelve a iniciar el servicio de indexación y abre Gonavo de nuevo, así que Gonavo sigue funcionando como antes.

### Français

La mise à jour pendant que Gonavo est ouvert est désormais plus fiable.

- Le programme d’installation attend maintenant que Gonavo et son service d’indexation soient complètement arrêtés avant de remplacer les fichiers. Auparavant, si Gonavo ne se fermait pas à temps, l’installation pouvait s’interrompre en cours de route et laisser Gonavo incapable de rechercher jusqu’au redémarrage de Windows.
- Si l’installation est tout de même annulée, par exemple avec le bouton Cancel, le programme d’installation redémarre le service d’indexation et rouvre Gonavo, qui continue donc de fonctionner comme avant.

### Deutsch

Updates bei geöffnetem Gonavo sind jetzt zuverlässiger.

- Das Setup wartet jetzt, bis Gonavo und sein Indexdienst vollständig beendet sind, bevor es Dateien ersetzt. Bisher konnte die Installation auf halbem Weg abbrechen, wenn sich Gonavo nicht rechtzeitig beendete, und Gonavo konnte dann bis zum Neustart von Windows nicht suchen.
- Wird eine Installation trotzdem abgebrochen, etwa mit der Schaltfläche Cancel, startet das Setup den Indexdienst neu und öffnet Gonavo wieder, sodass Gonavo weiter wie gewohnt funktioniert.

## v0.2.29

### Tiếng Việt

Giờ có thể tìm tệp ngay từ dòng lệnh.

- Gõ `gonavo q báo cáo .pdf` trong PowerShell, Command Prompt hay Windows Terminal để in các tệp khớp nhất, mỗi dòng một đường dẫn, không cần đặt từ khóa trong ngoặc kép. Bộ cài thêm Gonavo vào PATH nên lệnh chạy được trong các cửa sổ dòng lệnh mở sau khi cài, và gỡ mục này khi gỡ cài đặt.
- `-n 1` chỉ in kết quả khớp nhất, `--files` hoặc `--folders` chỉ in tệp hoặc thư mục, còn `in:` tìm chữ bên trong tài liệu giống như cửa sổ tìm. `--json` in thêm kích thước và thời điểm sửa cho tập lệnh, còn mã thoát cho biết có tìm thấy gì không.
- Kết quả chỉ gồm tệp và thư mục mà tài khoản đang dùng được phép mở. Thứ tự theo cùng quy tắc với cửa sổ tìm nhưng không dựa vào lịch sử sử dụng, nên script luôn nhận thứ tự ổn định. `gonavo --help` hiện hướng dẫn bằng tiếng Việt hoặc tiếng Anh theo ngôn ngữ giao diện.

### English

File search now works from the command line too.

- Type `gonavo q report .pdf` in PowerShell, Command Prompt or Windows Terminal to print the best matching files, one path per line, with no quotes needed around the words. Setup adds Gonavo to PATH, so the command works in terminals opened after installing, and removes it again when you uninstall.
- `-n 1` prints only the best match, `--files` or `--folders` keeps only files or folders, and `in:` looks inside documents just like the search window does. `--json` adds the size and modification time for scripts, and the exit code tells whether anything was found.
- Results only include files and folders your account can open. They follow the same ranking rules as the search window but leave out your usage history, so scripts get a stable order. `gonavo --help` explains everything in English or Vietnamese, following the interface language.

### 简体中文

现在也可以从命令行搜索文件。

- 在 PowerShell、命令提示符或 Windows 终端中输入 `gonavo q report .pdf`，即可列出最匹配的文件，每行一个路径，搜索词无需加引号。安装程序会把 Gonavo 加入 PATH，安装后新打开的终端即可使用该命令；卸载时会将其移除。
- `-n 1` 只显示最佳匹配，`--files` 或 `--folders` 只保留文件或文件夹，`in:` 与搜索窗口一样搜索文档中的文字。`--json` 会为脚本附加文件大小和修改时间，退出代码表示是否找到了结果。
- 结果只包含当前账户有权打开的文件和文件夹。排序规则与搜索窗口相同，但不参考使用记录，因此脚本得到的顺序是稳定的。`gonavo --help` 会根据界面语言以英语或越南语显示说明。

### 日本語

コマンド ラインからもファイルを検索できるようになりました。

- PowerShell、コマンド プロンプト、Windows ターミナルで `gonavo q report .pdf` と入力すると、最も一致するファイルを 1 行に 1 つずつ表示します。検索語を引用符で囲む必要はありません。セットアップが Gonavo を PATH に追加するため、インストール後に開いたターミナルでコマンドを使え、アンインストール時には削除されます。
- `-n 1` は最も一致する結果だけを表示し、`--files` または `--folders` はファイルまたはフォルダーだけに絞り込み、`in:` は検索ウィンドウと同じようにドキュメント内の文字を検索します。`--json` はスクリプト向けにサイズと更新日時を付け、終了コードで見つかったかどうかを示します。
- 結果には現在のアカウントで開けるファイルとフォルダーだけが含まれます。並び順は検索ウィンドウと同じ規則ですが使用履歴は反映しないため、スクリプトでは常に安定した順序になります。`gonavo --help` は表示言語に合わせて英語またはベトナム語で説明を表示します。

### Русский

Искать файлы теперь можно и из командной строки.

- Введите `gonavo q report .pdf` в PowerShell, командной строке или Windows Terminal, чтобы вывести наиболее подходящие файлы, по одному пути на строку; кавычки вокруг слов не нужны. Установщик добавляет Gonavo в PATH, поэтому команда работает в терминалах, открытых после установки, а при удалении эта запись убирается.
- `-n 1` выводит только лучшее совпадение, `--files` или `--folders` оставляют только файлы или папки, а `in:` ищет текст внутри документов так же, как окно поиска. `--json` добавляет размер и время изменения для скриптов, а код завершения показывает, найдено ли что-нибудь.
- В результаты попадают только файлы и папки, которые может открыть текущая учётная запись. Они упорядочены по тем же правилам, что и в окне поиска, но без учёта истории использования, поэтому порядок для скриптов стабилен. `gonavo --help` показывает справку на английском или вьетнамском в зависимости от языка интерфейса.

### 한국어

이제 명령줄에서도 파일을 검색할 수 있습니다.

- PowerShell, 명령 프롬프트 또는 Windows 터미널에서 `gonavo q report .pdf`를 입력하면 가장 일치하는 파일을 한 줄에 하나씩 표시합니다. 검색어를 따옴표로 묶을 필요가 없습니다. 설치 프로그램이 Gonavo를 PATH에 추가하므로 설치 후 새로 연 터미널에서 명령을 사용할 수 있으며, 제거할 때 다시 삭제합니다.
- `-n 1`은 가장 일치하는 결과만 표시하고, `--files` 또는 `--folders`는 파일 또는 폴더만 남기며, `in:`은 검색 창과 마찬가지로 문서 안의 텍스트를 검색합니다. `--json`은 스크립트용으로 크기와 수정 시간을 함께 출력하고, 종료 코드로 결과가 있는지 알려 줍니다.
- 결과에는 현재 계정이 열 수 있는 파일과 폴더만 포함됩니다. 검색 창과 같은 규칙으로 정렬하되 사용 기록은 반영하지 않으므로 스크립트에서 항상 안정된 순서를 얻습니다. `gonavo --help`는 인터페이스 언어에 따라 영어 또는 베트남어로 설명을 표시합니다.

### Español

Ahora también puedes buscar archivos desde la línea de comandos.

- Escribe `gonavo q report .pdf` en PowerShell, el Símbolo del sistema o Windows Terminal para mostrar los archivos que mejor coinciden, una ruta por línea, sin poner comillas alrededor de las palabras. El instalador añade Gonavo al PATH, de modo que el comando funciona en las terminales abiertas después de instalar, y lo quita al desinstalar.
- `-n 1` muestra solo la mejor coincidencia y `--files` o `--folders` deja solo archivos o carpetas. Con `in:` se busca texto dentro de los documentos, igual que en la ventana de búsqueda. `--json` añade el tamaño y la fecha de modificación para scripts, y el código de salida indica si se encontró algo.
- Los resultados solo incluyen archivos y carpetas que tu cuenta puede abrir. Se ordenan con las mismas reglas que en la ventana de búsqueda, pero sin tener en cuenta tu historial de uso, así que los scripts reciben un orden estable. `gonavo --help` lo explica todo en inglés o vietnamita, según el idioma de la interfaz.

### Français

La recherche de fichiers fonctionne désormais aussi en ligne de commande.

- Tapez `gonavo q report .pdf` dans PowerShell, l’invite de commandes ou Windows Terminal pour afficher les fichiers qui correspondent le mieux, un chemin par ligne, sans guillemets autour des mots. Le programme d’installation ajoute Gonavo au PATH : la commande fonctionne dans les terminaux ouverts après l’installation, et cette entrée est retirée à la désinstallation.
- `-n 1` n’affiche que le meilleur résultat, `--files` ou `--folders` ne garde que les fichiers ou les dossiers, et `in:` cherche du texte dans les documents, comme la fenêtre de recherche. `--json` ajoute la taille et la date de modification pour les scripts, et le code de sortie indique si quelque chose a été trouvé.
- Les résultats ne contiennent que les fichiers et dossiers que votre compte peut ouvrir. Ils sont classés selon les mêmes règles que dans la fenêtre de recherche, mais sans tenir compte de votre historique d’utilisation, afin que les scripts obtiennent un ordre stable. `gonavo --help` explique tout en anglais ou en vietnamien, selon la langue de l’interface.

### Deutsch

Die Dateisuche funktioniert jetzt auch über die Befehlszeile.

- Geben Sie in PowerShell, der Eingabeaufforderung oder Windows Terminal `gonavo q report .pdf` ein, um die am besten passenden Dateien auszugeben, einen Pfad pro Zeile, ohne Anführungszeichen um die Suchwörter. Das Setup fügt Gonavo zum PATH hinzu, sodass der Befehl in Terminals funktioniert, die nach der Installation geöffnet werden, und entfernt den Eintrag bei der Deinstallation wieder.
- `-n 1` gibt nur den besten Treffer aus, `--files` oder `--folders` behält nur Dateien oder Ordner, und `in:` sucht wie das Suchfenster Text in Dokumenten. `--json` liefert zusätzlich Größe und Änderungszeit für Skripte, und der Exit-Code zeigt, ob etwas gefunden wurde.
- Die Ergebnisse enthalten nur Dateien und Ordner, die Ihr Konto öffnen darf. Sie werden nach denselben Regeln wie im Suchfenster sortiert, aber ohne Ihren Nutzungsverlauf, damit Skripte eine stabile Reihenfolge erhalten. `gonavo --help` erklärt alles auf Englisch oder Vietnamesisch, passend zur Sprache der Oberfläche.

## v0.2.28

### Tiếng Việt

Kết quả tìm kiếm hiện đường dẫn đầy đủ.

- Dưới tên mỗi tệp và thư mục, Gonavo hiện toàn bộ đường dẫn của thư mục chứa nó, từ ổ đĩa trở xuống, thay vì chỉ tên thư mục cuối. Nhờ vậy dễ phân biệt các tệp và thư mục trùng tên nằm ở những nơi khác nhau.
- Khi đường dẫn quá dài, phần giữa được rút gọn bằng dấu ba chấm, còn ổ đĩa và hai thư mục cuối luôn hiện đủ.

### English

Search results show the full path.

- Under each file and folder name, Gonavo now shows the complete path of the folder that contains it, starting from the drive, instead of only the last folder name. This makes it easy to tell apart files and folders with the same name in different places.
- When a path is too long, its middle is shortened with an ellipsis, while the drive and the last two folders always stay visible.

### 简体中文

搜索结果显示完整路径。

- 在每个文件和文件夹名称下方，Gonavo 现在显示其所在文件夹从驱动器开始的完整路径，而不再只显示最后一级文件夹名。这样就能轻松区分位于不同位置的同名文件和文件夹。
- 路径过长时，中间部分以省略号缩短，驱动器和最后两级文件夹始终完整显示。

### 日本語

検索結果にフル パスを表示します。

- 各ファイルとフォルダーの名前の下に、最後のフォルダー名だけでなく、それを含むフォルダーのドライブからのフル パスを表示するようになりました。別の場所にある同じ名前のファイルやフォルダーを簡単に見分けられます。
- パスが長すぎる場合は中間部分を省略記号で短縮し、ドライブと最後の 2 つのフォルダーは常に表示します。

### Русский

В результатах поиска отображается полный путь.

- Под именем каждого файла и папки Gonavo теперь показывает полный путь к содержащей его папке, начиная с диска, а не только имя последней папки. Так легко отличить одноимённые файлы и папки, лежащие в разных местах.
- Если путь слишком длинный, его середина сокращается многоточием, а диск и две последние папки всегда видны.

### 한국어

검색 결과에 전체 경로가 표시됩니다.

- 각 파일과 폴더 이름 아래에 Gonavo는 이제 마지막 폴더 이름만이 아니라 그 항목이 들어 있는 폴더의 드라이브부터 시작하는 전체 경로를 표시합니다. 서로 다른 위치에 있는 같은 이름의 파일과 폴더를 쉽게 구별할 수 있습니다.
- 경로가 너무 길면 가운데 부분을 말줄임표로 줄이고, 드라이브와 마지막 두 폴더는 항상 표시합니다.

### Español

Los resultados de búsqueda muestran la ruta completa.

- Debajo del nombre de cada archivo y carpeta, Gonavo muestra ahora la ruta completa de la carpeta que lo contiene, desde la unidad, en lugar de solo el nombre de la última carpeta. Así es fácil distinguir archivos y carpetas con el mismo nombre en distintas ubicaciones.
- Cuando una ruta es demasiado larga, su parte central se acorta con puntos suspensivos y la unidad y las dos últimas carpetas siempre quedan visibles.

### Français

Les résultats de recherche affichent le chemin complet.

- Sous le nom de chaque fichier et dossier, Gonavo affiche désormais le chemin complet du dossier qui le contient, à partir du lecteur, au lieu du seul nom du dernier dossier. Il devient ainsi facile de distinguer des fichiers et dossiers portant le même nom à des emplacements différents.
- Lorsqu’un chemin est trop long, sa partie centrale est raccourcie par des points de suspension, tandis que le lecteur et les deux derniers dossiers restent toujours visibles.

### Deutsch

Suchergebnisse zeigen den vollständigen Pfad.

- Unter dem Namen jeder Datei und jedes Ordners zeigt Gonavo jetzt den vollständigen Pfad des übergeordneten Ordners ab dem Laufwerk an, statt nur den Namen des letzten Ordners. So lassen sich gleichnamige Dateien und Ordner an verschiedenen Orten leicht unterscheiden.
- Ist ein Pfad zu lang, wird sein mittlerer Teil durch Auslassungspunkte gekürzt, während das Laufwerk und die letzten beiden Ordner immer sichtbar bleiben.

## v0.2.27

### Tiếng Việt

Tìm tệp nhanh hơn, kết quả giữ nguyên.

- Khi xếp hạng kết quả, Gonavo bỏ qua sớm những nhóm tên tệp không thể khớp với từ khóa. Trong phép đo trên một triệu tên tệp thật, bước này chỉ còn khoảng một phần chín thời gian so với trước và trả về đúng các kết quả như bản cũ. Đổi lại, chỉ mục dùng thêm khoảng 2 byte bộ nhớ cho mỗi tệp.
- Trên máy có từ hai ổ đĩa trở lên, việc kiểm tra quyền truy cập tệp chạy trên các ổ cùng lúc thay vì lần lượt từng ổ.

### English

File search is faster, with the same results.

- When ranking results, Gonavo now skips early over groups of file names that cannot match the query. Measured on one million real file names, this step takes about a ninth of the time it used to and returns exactly the same results as before. In exchange, the index uses about 2 more bytes of memory per file.
- On computers with two or more drives, file access checks now run on all drives at once instead of one drive after another.

### 简体中文

文件搜索更快，结果不变。

- 对结果排序时，Gonavo 现在会提前跳过不可能匹配查询的文件名组。在一百万个真实文件名上测量，这一步只需原来约九分之一的时间，返回的结果与旧版本完全相同。作为代价，索引为每个文件多占用约 2 字节内存。
- 在有两个或更多驱动器的电脑上，文件访问权限检查现在在所有驱动器上同时进行，而不是逐个驱动器进行。

### 日本語

ファイル検索が速くなり、結果は変わりません。

- 結果の順位付けで、検索語に一致しえないファイル名のまとまりを早い段階で飛ばすようになりました。実在する 100 万件のファイル名で測定したところ、この処理にかかる時間は以前の約 9 分の 1 になり、結果は以前とまったく同じでした。その代わり、インデックスのメモリ使用量がファイル 1 件あたり約 2 バイト増えます。
- ドライブが 2 台以上あるコンピューターでは、ファイルのアクセス権の確認をドライブごとに順番に行うのではなく、すべてのドライブで同時に行います。

### Русский

Поиск файлов стал быстрее, результаты прежние.

- При ранжировании результатов Gonavo теперь заранее пропускает группы имён файлов, которые не могут совпасть с запросом. В замерах на миллионе реальных имён файлов этот шаг занимает около девятой части прежнего времени и возвращает те же результаты, что и раньше. Взамен индекс расходует примерно на 2 байта памяти больше на каждый файл.
- На компьютерах с двумя и более дисками права доступа к файлам теперь проверяются на всех дисках одновременно, а не на одном диске за другим.

### 한국어

파일 검색이 더 빨라졌고 결과는 그대로입니다.

- 결과의 순위를 매길 때 Gonavo는 이제 검색어와 일치할 수 없는 파일 이름 묶음을 미리 건너뜁니다. 실제 파일 이름 100만 개로 측정한 결과, 이 단계에 걸리는 시간이 이전의 약 9분의 1로 줄었고 결과는 이전 버전과 똑같았습니다. 그 대신 인덱스가 파일 하나당 약 2바이트의 메모리를 더 사용합니다.
- 드라이브가 두 개 이상인 컴퓨터에서는 파일 접근 권한 확인을 드라이브마다 차례로 하지 않고 모든 드라이브에서 동시에 합니다.

### Español

La búsqueda de archivos es más rápida y los resultados no cambian.

- Al ordenar los resultados, Gonavo ahora descarta de antemano los grupos de nombres de archivo que no pueden coincidir con la búsqueda. En mediciones con un millón de nombres de archivo reales, este paso tarda alrededor de una novena parte del tiempo anterior y devuelve exactamente los mismos resultados que antes. A cambio, el índice usa unos 2 bytes más de memoria por archivo.
- En equipos con dos o más unidades, la comprobación de permisos de acceso a los archivos se hace ahora en todas las unidades a la vez, en lugar de una unidad tras otra.

### Français

La recherche de fichiers est plus rapide, avec les mêmes résultats.

- Lors du classement des résultats, Gonavo écarte désormais d’emblée les groupes de noms de fichiers qui ne peuvent pas correspondre à la recherche. Mesurée sur un million de noms de fichiers réels, cette étape prend environ un neuvième du temps d’avant et renvoie exactement les mêmes résultats qu’auparavant. En contrepartie, l’index utilise environ 2 octets de mémoire de plus par fichier.
- Sur les ordinateurs dotés de deux lecteurs ou plus, la vérification des droits d’accès aux fichiers s’effectue désormais sur tous les lecteurs en même temps, et non plus un lecteur après l’autre.

### Deutsch

Die Dateisuche ist schneller, die Ergebnisse bleiben gleich.

- Beim Sortieren der Ergebnisse nach Relevanz überspringt Gonavo jetzt frühzeitig Gruppen von Dateinamen, die nicht zur Suchanfrage passen können. Gemessen an einer Million echter Dateinamen braucht dieser Schritt etwa ein Neuntel der bisherigen Zeit und liefert genau dieselben Ergebnisse wie zuvor. Dafür belegt der Index pro Datei etwa 2 Byte mehr Arbeitsspeicher.
- Auf Computern mit zwei oder mehr Laufwerken werden die Zugriffsrechte auf Dateien jetzt auf allen Laufwerken gleichzeitig geprüft statt nacheinander.

## v0.2.26

### Tiếng Việt

Trình cài đặt nay mang logo Gonavo.

- Logo Gonavo thay hình mặc định của Inno Setup ở góc trên các trang cài đặt và ở trang kết thúc. Ảnh có nhiều cỡ nên vẫn nét khi Windows phóng to giao diện.

### English

Setup now carries the Gonavo logo.

- The Gonavo logo replaces the default Inno Setup artwork in the corner of each Setup page and on the final page. The images come in several sizes, so they stay sharp when Windows scales the display.

### 简体中文

安装程序现在使用 Gonavo 标志。

- Gonavo 标志取代了 Inno Setup 的默认图片，显示在安装程序各页面的角落和最后一页上。图片提供多种尺寸，因此在 Windows 缩放显示时依然清晰。

### 日本語

セットアップに Gonavo のロゴが表示されるようになりました。

- セットアップの各ページの隅と最後のページで、Inno Setup の既定の画像に代わって Gonavo のロゴが表示されます。画像は複数のサイズを用意しているため、Windows で表示が拡大されてもくっきり表示されます。

### Русский

Установщик теперь показывает логотип Gonavo.

- Логотип Gonavo заменил стандартные изображения Inno Setup в углу каждой страницы установщика и на последней странице. Изображения есть в нескольких размерах, поэтому остаются чёткими при масштабировании экрана в Windows.

### 한국어

이제 설치 프로그램에 Gonavo 로고가 표시됩니다.

- 설치 프로그램 각 페이지의 모서리와 마지막 페이지에서 Inno Setup 기본 이미지 대신 Gonavo 로고가 표시됩니다. 이미지가 여러 크기로 제공되므로 Windows에서 화면 배율을 높여도 선명합니다.

### Español

El instalador ahora muestra el logotipo de Gonavo.

- El logotipo de Gonavo sustituye las imágenes predeterminadas de Inno Setup en la esquina de cada página del instalador y en la página final. Las imágenes vienen en varios tamaños, así que se ven nítidas cuando Windows escala la pantalla.

### Français

Le programme d’installation affiche désormais le logo de Gonavo.

- Le logo de Gonavo remplace les images par défaut d’Inno Setup dans le coin de chaque page du programme d’installation et sur la dernière page. Les images existent en plusieurs tailles et restent nettes lorsque Windows met l’affichage à l’échelle.

### Deutsch

Das Setup zeigt jetzt das Gonavo-Logo.

- Das Gonavo-Logo ersetzt die Standardbilder von Inno Setup in der Ecke jeder Setup-Seite und auf der letzten Seite. Die Bilder liegen in mehreren Größen vor und bleiben scharf, wenn Windows die Anzeige skaliert.

## v0.2.25

### Tiếng Việt

Trình cài đặt nay giải thích Gonavo dùng internet vào những việc gì và cho phép tắt gợi ý tìm kiếm trên web cùng tự động kiểm tra cập nhật ngay khi cài. Hai lệnh mới làm được việc tương tự từ cửa sổ dòng lệnh.

- Trang Privacy mới trong trình cài đặt cho biết Gonavo không có tài khoản, không thu thập dữ liệu sử dụng và không gửi báo cáo lỗi, chỉ kết nối internet cho hai tính năng: gợi ý tìm kiếm trên web gửi chữ của truy vấn thường tới Google (không bao giờ gửi phép tính, đường dẫn hay truy vấn bắt đầu bằng từ khóa trang như `yt`), còn tự động kiểm tra cập nhật hỏi GitHub về bản mới nhất mỗi ngày một lần. Đánh dấu ô trên trang để tắt tính năng tương ứng cho tài khoản Windows đang đăng nhập. Ô để trống giữ nguyên cài đặt hiện có, nên nâng cấp không ghi đè lựa chọn trước đó.
- Lệnh `gonavo enable` và `gonavo disable`, kèm `web-suggestions` hoặc `update-check`, bật hoặc tắt hai tính năng này từ cửa sổ dòng lệnh hay tập lệnh, và Gonavo đang chạy áp dụng ngay. Hai công tắc vẫn nằm trong Cài đặt Gonavo, ở mục Gợi ý tìm kiếm trên web và Tự động kiểm tra cập nhật.
- Khi cài ở chế độ im lặng hoặc cập nhật từ trong ứng dụng, trang Privacy không hiện và cài đặt được giữ nguyên. Tập lệnh cài bằng PowerShell in thêm một dòng về quyền riêng tư kèm lệnh tắt cả hai tính năng.

### English

Setup now explains how Gonavo uses the internet and can turn off web search suggestions and automatic update checks during installation. Two new commands make the same change from a terminal.

- A new Privacy page in Setup states that Gonavo has no accounts, telemetry or crash reporting, and goes online for only two features: web search suggestions send the text of plain searches to Google (never calculations, paths or searches that start with a site keyword such as `yt`), and automatic update checks ask GitHub for the latest release once a day. Tick a box on the page to turn that feature off for the signed-in Windows account. A clear box keeps the current setting, so upgrading never overwrites an earlier choice.
- `gonavo enable` and `gonavo disable`, followed by `web-suggestions` or `update-check`, turn these features on or off from a terminal or script, and a running Gonavo applies the change right away. Both switches are still in Gonavo Settings as Web search suggestions and Check for updates automatically.
- Silent installs and in-app updates skip the Privacy page and keep existing settings. The PowerShell install script prints a short privacy note with the command that turns both features off.

### 简体中文

安装程序现在会说明 Gonavo 如何使用网络，并可在安装时关闭网页搜索建议和自动检查更新。两个新命令也能在终端中完成同样的更改。

- 安装程序新增“Privacy”页面，说明 Gonavo 没有账户、遥测和崩溃报告，只有两个功能会联网：网页搜索建议会把普通搜索的文字发送给 Google（从不发送计算、路径或以 `yt` 等网站关键字开头的搜索），自动检查更新每天向 GitHub 查询一次最新版本。在该页面勾选复选框，即可为当前登录的 Windows 账户关闭对应功能。保持不勾选则沿用现有设置，因此升级不会覆盖之前的选择。
- 在 `gonavo enable` 或 `gonavo disable` 后加上 `web-suggestions` 或 `update-check`，即可在终端或脚本中开启或关闭这些功能，正在运行的 Gonavo 会立即应用更改。这两个开关仍在 Gonavo 设置中，分别是“网页搜索建议”和“自动检查更新”。
- 静默安装和应用内更新会跳过“Privacy”页面并保留现有设置。PowerShell 安装脚本会显示一段简短的隐私说明，以及同时关闭这两个功能的命令。

### 日本語

セットアップで Gonavo のインターネットの使い方を確認し、インストール時に Web 検索候補とアップデートの自動確認をオフにできるようになりました。新しい 2 つのコマンドを使うと、ターミナルからも同じ変更ができます。

- セットアップに追加された「Privacy」ページでは、Gonavo にはアカウント、テレメトリ、クラッシュ レポートがなく、インターネットに接続するのは 2 つの機能だけだと説明します。Web 検索候補は通常の検索の文字列を Google に送信し（計算、パス、`yt` などのサイト キーワードで始まる検索は送信しません）、アップデートの自動確認は 1 日 1 回 GitHub に最新リリースを問い合わせます。ページでチェック ボックスをオンにすると、サインイン中の Windows アカウントでその機能がオフになります。チェックを入れなければ現在の設定がそのまま保たれるため、アップグレードで以前の選択が上書きされることはありません。
- `gonavo enable` または `gonavo disable` のあとに `web-suggestions` か `update-check` を付けると、ターミナルやスクリプトからこれらの機能をオン・オフでき、実行中の Gonavo にはすぐに反映されます。2 つのスイッチは引き続き Gonavo 設定の「Web 検索候補」と「アップデートを自動的に確認」にあります。
- サイレント インストールとアプリ内アップデートでは「Privacy」ページは表示されず、既存の設定がそのまま保たれます。PowerShell のインストール スクリプトは、プライバシーに関する短い説明と、両方の機能をオフにするコマンドを表示します。

### Русский

Установщик теперь объясняет, как Gonavo использует интернет, и позволяет отключить подсказки веб-поиска и автоматическую проверку обновлений прямо при установке. Две новые команды делают то же самое из терминала.

- Новая страница «Privacy» в установщике сообщает, что у Gonavo нет учётных записей, телеметрии и отчётов о сбоях, а в интернет он выходит только ради двух функций: подсказки веб-поиска отправляют в Google текст обычных запросов (вычисления, пути и запросы, начинающиеся с ключевого слова сайта вроде `yt`, не отправляются никогда), а автоматическая проверка обновлений раз в день запрашивает у GitHub последний выпуск. Отметьте флажок на странице, чтобы отключить соответствующую функцию для текущей учётной записи Windows. Пустой флажок сохраняет текущую настройку, поэтому обновление не перезапишет прежний выбор.
- Команды `gonavo enable` и `gonavo disable` с аргументом `web-suggestions` или `update-check` включают и отключают эти функции из терминала или скрипта, а запущенный Gonavo сразу применяет изменение. Оба переключателя по-прежнему есть в Настройках Gonavo: «Подсказки веб-поиска» и «Проверять обновления автоматически».
- При тихой установке и обновлении из приложения страница «Privacy» не показывается, а настройки сохраняются. Сценарий установки для PowerShell выводит короткую заметку о конфиденциальности и команду, которая отключает обе функции.

### 한국어

이제 설치 프로그램에서 Gonavo가 인터넷을 사용하는 방식을 설명하고, 설치하는 동안 웹 검색 추천과 자동 업데이트 확인을 끌 수 있습니다. 새 명령 두 개로 터미널에서도 같은 설정을 바꿀 수 있습니다.

- 설치 프로그램에 새로 추가된 Privacy 페이지는 Gonavo에 계정, 원격 분석, 충돌 보고가 없고 두 기능에서만 인터넷에 연결한다고 설명합니다. 웹 검색 추천은 일반 검색어를 Google에 보내며(계산식, 경로, `yt` 같은 사이트 키워드로 시작하는 검색은 보내지 않음), 자동 업데이트 확인은 하루에 한 번 GitHub에서 최신 릴리스를 확인합니다. 페이지에서 확인란을 선택하면 로그인한 Windows 계정에서 해당 기능이 꺼집니다. 확인란을 비워 두면 현재 설정이 유지되므로 업그레이드해도 이전 선택을 덮어쓰지 않습니다.
- `gonavo enable` 또는 `gonavo disable` 뒤에 `web-suggestions`나 `update-check`를 붙이면 터미널이나 스크립트에서 이 기능을 켜고 끌 수 있으며, 실행 중인 Gonavo에 바로 적용됩니다. 두 스위치는 계속 Gonavo 설정의 웹 검색 추천과 자동으로 업데이트 확인에 있습니다.
- 무인 설치와 앱 내 업데이트에서는 Privacy 페이지가 나타나지 않고 기존 설정이 그대로 유지됩니다. PowerShell 설치 스크립트는 개인 정보 보호에 관한 짧은 안내와 두 기능을 모두 끄는 명령을 출력합니다.

### Español

El instalador ahora explica cómo usa Gonavo internet y permite desactivar las sugerencias de búsqueda web y la búsqueda automática de actualizaciones durante la instalación. Dos comandos nuevos hacen el mismo cambio desde una terminal.

- La nueva página Privacy del instalador explica que Gonavo no tiene cuentas, telemetría ni informes de errores, y que solo se conecta a internet para dos funciones: las sugerencias de búsqueda web envían a Google el texto de las búsquedas normales (nunca cálculos, rutas ni búsquedas que empiezan con una palabra clave de sitio como `yt`), y la búsqueda automática de actualizaciones consulta a GitHub la última versión una vez al día. Al marcar una casilla de la página, esa función se desactiva para la cuenta de Windows con la sesión iniciada. Una casilla sin marcar conserva el ajuste actual, así que actualizar nunca sobrescribe una elección anterior.
- `gonavo enable` y `gonavo disable`, seguidos de `web-suggestions` o `update-check`, activan o desactivan estas funciones desde una terminal o un script, y Gonavo aplica el cambio al instante si está en ejecución. Ambos interruptores siguen en Configuración de Gonavo como Sugerencias de búsqueda web y Buscar actualizaciones automáticamente.
- Las instalaciones silenciosas y las actualizaciones desde la aplicación omiten la página Privacy y conservan la configuración existente. El script de instalación de PowerShell muestra una breve nota de privacidad con el comando que desactiva ambas funciones.

### Français

Le programme d’installation explique désormais comment Gonavo utilise Internet et permet de désactiver les suggestions de recherche web et la recherche automatique des mises à jour dès l’installation. Deux nouvelles commandes font la même chose depuis un terminal.

- La nouvelle page Privacy du programme d’installation indique que Gonavo n’a ni compte, ni télémétrie, ni rapport de plantage, et qu’il ne se connecte à Internet que pour deux fonctions : les suggestions de recherche web envoient à Google le texte des recherches ordinaires (jamais les calculs, les chemins ni les recherches qui commencent par un mot-clé de site comme `yt`), et la recherche automatique des mises à jour demande à GitHub la dernière version une fois par jour. Cocher une case de la page désactive la fonction correspondante pour le compte Windows connecté. Une case non cochée conserve le réglage actuel, si bien qu’une mise à niveau n’écrase jamais un choix précédent.
- `gonavo enable` et `gonavo disable`, suivis de `web-suggestions` ou `update-check`, activent ou désactivent ces fonctions depuis un terminal ou un script, et Gonavo applique aussitôt le changement s’il est en cours d’exécution. Les deux interrupteurs restent dans les Paramètres Gonavo : « Suggestions de recherche web » et « Rechercher les mises à jour automatiquement ».
- Les installations silencieuses et les mises à jour depuis l’application n’affichent pas la page Privacy et conservent les réglages existants. Le script d’installation PowerShell affiche une courte note sur la confidentialité avec la commande qui désactive les deux fonctions.

### Deutsch

Das Setup erklärt jetzt, wie Gonavo das Internet nutzt, und kann Websuchvorschläge und die automatische Suche nach Updates schon bei der Installation ausschalten. Zwei neue Befehle erledigen dasselbe im Terminal.

- Die neue Seite „Privacy“ im Setup erklärt, dass Gonavo keine Konten, keine Telemetrie und keine Absturzberichte hat und nur für zwei Funktionen ins Internet geht: Websuchvorschläge senden den Text normaler Suchen an Google (nie Berechnungen, Pfade oder Suchen, die mit einem Website-Kürzel wie `yt` beginnen), und die automatische Suche nach Updates fragt einmal am Tag bei GitHub nach der neuesten Version. Ein Häkchen auf der Seite schaltet die jeweilige Funktion für das angemeldete Windows-Konto aus. Ein leeres Kästchen behält die aktuelle Einstellung bei, sodass ein Upgrade eine frühere Wahl nie überschreibt.
- `gonavo enable` und `gonavo disable` mit `web-suggestions` oder `update-check` schalten diese Funktionen im Terminal oder in Skripten ein oder aus, und ein laufendes Gonavo übernimmt die Änderung sofort. Beide Schalter bleiben in den Gonavo Einstellungen als „Websuchvorschläge“ und „Automatisch nach Updates suchen“.
- Stille Installationen und Updates aus der App überspringen die Seite „Privacy“ und behalten die vorhandenen Einstellungen. Das PowerShell-Installationsskript zeigt einen kurzen Datenschutzhinweis mit dem Befehl, der beide Funktionen ausschaltet.

## v0.2.24

### Tiếng Việt

Gonavo có biểu tượng mới theo phong cách kính lỏng (Liquid Glass) của macOS: một chiếc kính lúp bằng kính mờ với mũi tên › bên trong, trên nền xanh trời chuyển sang chàm, cùng bộ biểu tượng tự vẽ đồng bộ trong toàn bộ giao diện.

- Biểu tượng ứng dụng mới xuất hiện ở thanh tác vụ, khay hệ thống, trình cài đặt, Cài đặt Gonavo và trang Giới thiệu. Ở cỡ nhỏ như khay hệ thống, biểu tượng tự lược bớt chi tiết để vẫn rõ nét.
- Trong trình khởi chạy, bốn chế độ (Ứng dụng, Tệp, Thao tác, Bộ nhớ tạm) và các kết quả tìm trên web, dấu trang, máy tính, thao tác nay nằm trong ô kính màu riêng, dễ nhận ra hơn khi lướt danh sách.
- Cài đặt Gonavo dùng bộ biểu tượng vector mới cho các trang, ổ đĩa, nút Sao chép và trạng thái cập nhật, không còn phụ thuộc phông biểu tượng của Windows nên hiển thị giống nhau trên mọi máy.

### English

Gonavo has a new icon in the style of macOS Liquid Glass: a frosted glass magnifier with a › arrow inside, on a sky-blue to indigo background, plus a matching set of hand-drawn symbols across the whole interface.

- The new app icon appears on the taskbar, in the system tray, in Setup, in Gonavo Settings and on the About page. At small sizes such as the tray it drops fine detail so it stays crisp.
- In the launcher, the four modes (Applications, Files, Actions, Clipboard) and web search, bookmark, calculator and action results now sit in their own colored glass tiles, making them easier to spot while scanning the list.
- Gonavo Settings uses new vector symbols for its pages, drives, the Copy button and update status, and no longer depends on Windows icon fonts, so it looks the same on every PC.

### 简体中文

Gonavo 换上了 macOS 液态玻璃（Liquid Glass）风格的新图标：一枚内含 › 箭头的磨砂玻璃放大镜，背景由天蓝渐变到靛蓝，整个界面也换上了与之统一的自绘图标。

- 新的应用图标会出现在任务栏、系统托盘、安装程序、Gonavo 设置和“关于”页面中。在托盘等小尺寸下，图标会自动简化细节以保持清晰。
- 在启动器中，四种模式（应用、文件、操作、剪贴板）以及网页搜索、书签、计算器和操作结果现在都显示在各自的彩色玻璃图块中，浏览列表时更容易辨认。
- Gonavo 设置的页面、硬盘、“复制”按钮和更新状态都改用新的矢量图标，不再依赖 Windows 图标字体，因此在每台电脑上显示效果一致。

### 日本語

Gonavo のアイコンが macOS の Liquid Glass スタイルに生まれ変わりました。スカイブルーからインディゴへのグラデーションの上に、› 矢印を収めたすりガラスの虫眼鏡を配し、インターフェース全体にも統一感のある自作アイコンを採用しました。

- 新しいアプリ アイコンは、タスク バー、システム トレイ、セットアップ、Gonavo 設定、「情報」ページに表示されます。トレイなどの小さいサイズでは細部を省いて、くっきり見えるようにしています。
- ランチャーでは、4 つのモード（アプリ、ファイル、アクション、クリップボード）と、Web 検索、ブックマーク、電卓、アクションの結果がそれぞれ色付きのガラス タイルに収まり、一覧を流し見しても見分けやすくなりました。
- Gonavo 設定のページ、ドライブ、「コピー」ボタン、更新状態に新しいベクター アイコンを使い、Windows のアイコン フォントに依存しなくなったため、どの PC でも同じ見た目になります。

### Русский

У Gonavo новый значок в стиле macOS Liquid Glass: матовая стеклянная лупа со стрелкой › внутри на фоне от небесно-голубого к индиго, а также единый набор собственных значков во всём интерфейсе.

- Новый значок приложения виден на панели задач, в области уведомлений, в установщике, в Настройках Gonavo и на странице «О программе». В малых размерах, например в области уведомлений, он упрощается, чтобы оставаться чётким.
- В панели запуска четыре режима (Приложения, Файлы, Действия, Буфер обмена), а также результаты веб-поиска, закладок, калькулятора и действий теперь отображаются в собственных цветных стеклянных плитках, и их легче заметить при просмотре списка.
- Настройки Gonavo используют новые векторные значки для страниц, дисков, кнопки «Копировать» и состояния обновления и больше не зависят от шрифтов значков Windows, поэтому выглядят одинаково на любом компьютере.

### 한국어

Gonavo의 아이콘이 macOS Liquid Glass 스타일로 새로워졌습니다. 하늘색에서 남색으로 이어지는 배경 위에 › 화살표를 담은 반투명 유리 돋보기를 올렸고, 화면 전체에도 이와 어울리는 직접 그린 아이콘을 적용했습니다.

- 새 앱 아이콘은 작업 표시줄, 시스템 트레이, 설치 프로그램, Gonavo 설정과 정보 페이지에 표시됩니다. 트레이처럼 작은 크기에서는 세부 묘사를 줄여 선명하게 보입니다.
- 런처의 네 가지 모드(앱, 파일, 작업, 클립보드)와 웹 검색, 북마크, 계산기, 작업 결과가 각자의 색 유리 타일에 표시되어 목록을 훑어볼 때 더 쉽게 구분됩니다.
- Gonavo 설정의 페이지, 드라이브, 복사 버튼, 업데이트 상태에 새 벡터 아이콘을 사용하며, 더 이상 Windows 아이콘 글꼴에 의존하지 않아 어느 PC에서나 똑같이 보입니다.

### Español

Gonavo estrena un icono al estilo Liquid Glass de macOS: una lupa de cristal esmerilado con una flecha › en su interior, sobre un fondo que pasa del azul cielo al índigo, junto con un conjunto de símbolos dibujados a medida en toda la interfaz.

- El nuevo icono de la aplicación aparece en la barra de tareas, en la bandeja del sistema, en el instalador, en Configuración de Gonavo y en la página Acerca de. En tamaños pequeños, como la bandeja, omite detalles finos para verse nítido.
- En el lanzador, los cuatro modos (Aplicaciones, Archivos, Acciones, Portapapeles) y los resultados de búsqueda web, marcadores, calculadora y acciones aparecen ahora en sus propias fichas de cristal de color, más fáciles de distinguir al recorrer la lista.
- Configuración de Gonavo usa nuevos símbolos vectoriales para sus páginas, unidades, el botón Copiar y el estado de actualización, y ya no depende de las fuentes de iconos de Windows, por lo que se ve igual en cualquier PC.

### Français

Gonavo adopte une nouvelle icône dans le style Liquid Glass de macOS : une loupe en verre dépoli contenant une flèche ›, sur un fond dégradé du bleu ciel à l’indigo, accompagnée d’un jeu de symboles dessinés sur mesure dans toute l’interface.

- La nouvelle icône apparaît dans la barre des tâches, la zone de notification, le programme d’installation, les Paramètres Gonavo et la page À propos. Aux petites tailles, comme dans la zone de notification, elle simplifie ses détails pour rester nette.
- Dans le lanceur, les quatre modes (Applications, Fichiers, Actions, Presse-papiers) ainsi que les résultats de recherche web, de favoris, de calculatrice et d’actions s’affichent désormais dans leurs propres tuiles de verre colorées, plus faciles à repérer en parcourant la liste.
- Les Paramètres Gonavo utilisent de nouveaux symboles vectoriels pour les pages, les disques, le bouton Copier et l’état des mises à jour, et ne dépendent plus des polices d’icônes de Windows : l’affichage est identique sur tous les PC.

### Deutsch

Gonavo hat ein neues Symbol im Stil von macOS Liquid Glass: eine Lupe aus Milchglas mit einem ›-Pfeil darin, auf einem Hintergrund, der von Himmelblau in Indigo übergeht, dazu passende, selbst gezeichnete Symbole in der gesamten Oberfläche.

- Das neue App-Symbol erscheint in der Taskleiste, im Infobereich, im Setup, in den Gonavo Einstellungen und auf der Seite „Über“. In kleinen Größen wie im Infobereich verzichtet es auf feine Details und bleibt so scharf.
- Im Launcher stehen die vier Modi (Apps, Dateien, Aktionen, Zwischenablage) sowie Websuche-, Lesezeichen-, Rechner- und Aktionsergebnisse jetzt in eigenen farbigen Glaskacheln und sind beim Überfliegen der Liste leichter zu erkennen.
- Die Gonavo Einstellungen verwenden neue Vektorsymbole für Seiten, Laufwerke, die Schaltfläche „Kopieren“ und den Update-Status und hängen nicht mehr von Windows-Symbolschriften ab, sodass sie auf jedem PC gleich aussehen.

## v0.2.23

### Tiếng Việt

Bản cập nhật này tinh chỉnh giao diện và độ ổn định trên cả trình khởi chạy lẫn cửa sổ Cài đặt, giúp dùng thoải mái hơn trên mọi ngôn ngữ, hiệu ứng kính và máy nhiều ổ đĩa.

- Dấu trang trình duyệt có biểu tượng ruy-băng riêng màu hổ phách để phân biệt ngay với kết quả tìm kiếm trên web, và cả 5 nút lọc kết quả luôn hiển thị đầy đủ trên mọi ngôn ngữ.
- Menu chuột phải của trình khởi chạy đổi màu theo đúng hiệu ứng kính đang chọn (như Kính sáng hay kính tối). Cửa sổ Cài đặt và menu cũng hỗ trợ chế độ Tương phản cao của Windows.
- Trang Tìm kiếm trong Cài đặt hỗ trợ cuộn dọc khi máy có nhiều ổ đĩa, tránh tràn hay đè chữ ở các dòng ghi chú dài, đồng thời làm rõ hơn thẻ trạng thái dịch vụ.
- Cửa sổ Cài đặt hỗ trợ chuyển nhanh giữa 4 trang bằng `Ctrl+1` đến `Ctrl+4` hoặc `Ctrl+Tab`, cuộn bằng phím mũi tên hay `PageUp` / `PageDown`, và vẽ lại ngay khi kéo sang màn hình có độ phóng đại khác.
- Sửa phím tắt `Ctrl+4` mở Bộ nhớ tạm để không bị trượt lệnh khi giữ phím `4` lâu hơn phím `Ctrl`.

### English

This update refines the look and stability of both the launcher and Gonavo Settings, making everyday use smoother across languages, glass styles, multi-drive setups and display scales.

- Browser bookmarks now have their own amber ribbon icon to stand apart from web searches, and all five filter chips stay visible in every language.
- The launcher's right-click menu matches the active glass appearance (such as Light Glass or dark glass), and both Gonavo Settings and popup menus support Windows High Contrast mode.
- The Search page in Gonavo Settings scrolls when your PC has many drives, keeps wrapped notes from overlapping cards, and improves spacing and contrast on the service status badge.
- Gonavo Settings supports keyboard navigation (`Ctrl+1` through `Ctrl+4` or `Ctrl+Tab` to switch pages, arrow keys and `PageUp` / `PageDown` to scroll) and repaints immediately when moved across monitors with different scaling.
- Fixed `Ctrl+4` (Clipboard) so holding `4` slightly longer than `Ctrl` no longer misses opening Windows clipboard history.

### 简体中文

本次更新优化了启动器与 Gonavo 设置的界面细节与稳定性，让不同语言、外观效果、多硬盘和不同缩放屏幕下的使用体验都更顺畅。

- 浏览器书签现已拥有独立的琥珀色书签图标，便于与网页搜索一眼区分；全部 5 个结果筛选标签在每种界面语言下都会完整显示。
- 启动器的右键菜单会自动匹配当前选择的外观效果（如浅色玻璃或深色玻璃），Gonavo 设置和弹出菜单也已支持 Windows 高对比度模式。
- Gonavo 设置中的“搜索”页面在硬盘较多时支持垂直滚动，修复长说明文字换行重叠的问题，并优化了索引服务状态标签的间距与对比度。
- Gonavo 设置支持键盘操作（使用 `Ctrl+1` 到 `Ctrl+4` 或 `Ctrl+Tab` 切换页面，使用方向键和 `PageUp` / `PageDown` 滚动），拖到不同缩放比例的显示器时会立即重绘。
- 修复了按 `Ctrl+4` 打开剪贴板时，若数字键 `4` 松开稍慢于 `Ctrl` 可能无法触发剪贴板历史的问题。

### 日本語

ランチャーと Gonavo 設定の見た目と安定性を磨き上げ、すべての言語、外観スタイル、複数ドライブ環境、異なる拡大率のモニターで快適に使えるようにしました。

- ブラウザーのブックマークに専用のアンバー色のリボン アイコンを付け、Web 検索とひと目で区別できるようになりました。5 つのフィルター チップもすべての言語で欠けずに表示されます。
- ランチャーの右クリック メニューが選択中の外観（ライトグラスやダーク系）に合うようになり、Gonavo 設定とメニューの両方が Windows のハイ コントラストに対応しました。
- Gonavo 設定の「検索」ページはドライブが多いときに縦スクロールできるようになり、複数行の注記の重なりを防ぎ、サービス状態バッジの余白とコントラストを改善しました。
- Gonavo 設定でキーボード操作（`Ctrl+1` から `Ctrl+4` または `Ctrl+Tab` でページ切替、矢印キーや `PageUp` / `PageDown` でスクロール）が使えるようになり、拡大率の異なるモニターへ移動した際もすぐに再描画します。
- `Ctrl+4` でクリップボードを開く際、`Ctrl` より `4` キーを少し長く押したままでも失敗しないよう修正しました。

### Русский

Это обновление улучшает внешний вид и стабильность панели запуска и Настроек Gonavo, делая работу удобнее на всех языках, со всеми стилями стекла, несколькими дисками и разным масштабом экрана.

- Закладки браузеров получили собственный янтарный значок ленты, чтобы сразу отличаться от веб-поиска, а все пять фильтров результатов теперь помещаются на любом языке.
- Контекстное меню панели запуска подстраивается под выбранное оформление (например, Светлое стекло или тёмные темы), а Настройки Gonavo и всплывающие меню поддерживают высокую контрастность Windows.
- Страница «Поиск» в Настройках Gonavo прокручивается, если на компьютере много дисков, корректно размещает многострочные пояснения без наложений и улучшает отступы и контрастность значка состояния службы.
- В Настройках Gonavo появилась навигация с клавиатуры (`Ctrl+1` .. `Ctrl+4` или `Ctrl+Tab` для смены страниц, стрелки и `PageUp` / `PageDown` для прокрутки), а при переносе на экран с другим масштабом окно перерисовывается сразу.
- Исправлена комбинация `Ctrl+4` для открытия Буфера обмена: удержание клавиши `4` чуть дольше `Ctrl` больше не мешает открытию истории буфера.

### 한국어

이번 업데이트는 런처와 Gonavo 설정의 화면 완성도와 안정성을 다듬어, 모든 언어와 화면 스타일, 다중 드라이브 및 다양한 배율 모니터에서 더 쾌적하게 사용할 수 있게 합니다.

- 브라우저 북마크에 전용 호박색 리본 아이콘이 생겨 웹 검색과 한눈에 구분되며, 5개의 필터 칩이 모든 언어에서 잘리지 않고 표시됩니다.
- 런처의 오른쪽 클릭 메뉴가 현재 선택한 화면 스타일(라이트 글래스 또는 어두운 스타일)에 맞춰 바뀌며, Gonavo 설정과 팝업 메뉴도 Windows 고대비 모드를 지원합니다.
- Gonavo 설정의 검색 페이지는 드라이브가 많을 때 세로 스크롤을 지원하고, 여러 줄 안내 문구가 겹치지 않게 조정했으며, 색인 서비스 상태 배지의 간격과 대비를 개선했습니다.
- Gonavo 설정에서 키보드 이동(`Ctrl+1` ~ `Ctrl+4` 또는 `Ctrl+Tab`으로 페이지 전환, 화살표 및 `PageUp` / `PageDown`으로 스크롤)을 지원하며, 배율이 다른 모니터로 옮길 때 즉시 다시 그립니다.
- `Ctrl+4`로 클립보드를 열 때 숫자 `4` 키를 `Ctrl`보다 약간 더 오래 눌러도 놓치지 않도록 수정했습니다.

### Español

Esta actualización pule el aspecto y la estabilidad tanto del lanzador como de Configuración de Gonavo, mejorando el uso diario en todos los idiomas, estilos de cristal, equipos con varias unidades y distintas escalas de pantalla.

- Los marcadores del navegador ahora tienen su propio icono de cinta ámbar para distinguirse de las búsquedas web, y los cinco filtros de resultados permanecen siempre visibles en todos los idiomas.
- El menú contextual del lanzador se adapta a la apariencia elegida (como Cristal claro o estilos oscuros), y tanto Configuración de Gonavo como los menús emergentes son compatibles con el modo de contraste alto de Windows.
- La página Búsqueda de Configuración de Gonavo permite desplazarse cuando hay muchas unidades, evita que las notas largas se superpongan y mejora el espaciado y el contraste de la etiqueta de estado del servicio.
- Configuración de Gonavo admite navegación con teclado (`Ctrl+1` a `Ctrl+4` o `Ctrl+Tab` para cambiar de página, flechas y `PageUp` / `PageDown` para desplazarse) y se vuelve a dibujar al instante al moverla entre monitores con distinta escala.
- Se corrigió `Ctrl+4` (Portapapeles) para que mantener pulsado `4` un poco más que `Ctrl` ya no impida abrir el historial del portapapeles.

### Français

Cette mise à jour peaufine l’interface et la stabilité du lanceur comme des Paramètres Gonavo, pour un usage plus fluide dans toutes les langues, avec chaque apparence, plusieurs disques et différents réglages de mise à l’échelle.

- Les favoris du navigateur disposent désormais de leur propre icône ruban ambrée afin de se distinguer des recherches web, et les cinq filtres de résultats restent visibles dans toutes les langues.
- Le menu contextuel du lanceur suit l’apparence active (comme Verre clair ou les styles sombres), et les Paramètres Gonavo ainsi que les menus prennent en charge le mode Contraste élevé de Windows.
- La page Recherche des Paramètres Gonavo défile lorsque votre PC comporte de nombreux disques, évite le chevauchement des notes sur plusieurs lignes et améliore l’espacement ainsi que le contraste du badge d’état du service.
- Les Paramètres Gonavo prennent en charge la navigation au clavier (`Ctrl+1` à `Ctrl+4` ou `Ctrl+Tab` pour changer de page, flèches et `PageUp` / `PageDown` pour défiler) et se redessinent aussitôt lors d’un passage vers un écran à une autre mise à l’échelle.
- Correction de `Ctrl+4` (Presse-papiers) afin que maintenir la touche `4` un peu plus longtemps que `Ctrl` n’empêche plus d’ouvrir l’historique du presse-papiers.

### Deutsch

Dieses Update verfeinert Optik und Stabilität sowohl im Launcher als auch in den Gonavo Einstellungen, für eine flüssigere Bedienung in allen Sprachen, Glasstilen, auf Rechnern mit vielen Laufwerken und bei unterschiedlichen Bildschirm-Skalierungen.

- Browser-Lesezeichen haben jetzt ein eigenes bernsteinfarbenes Lesezeichen-Symbol, um sich klar von Websuchen abzuheben, und alle fünf Filter-Chips bleiben in jeder Sprache vollständig sichtbar.
- Das Kontextmenü des Launchers passt sich dem gewählten Erscheinungsbild an (etwa Helles Glas oder dunkle Stile), und sowohl die Gonavo Einstellungen als auch Menüs unterstützen den Windows-Modus für hohen Kontrast.
- Die Seite Suche in den Gonavo Einstellungen lässt sich bei vielen Laufwerken vertikal scrollen, verhindert Überlappungen mehrzeiliger Hinweise und verbessert Abstand und Kontrast der Dienststatus-Anzeige.
- Die Gonavo Einstellungen lassen sich per Tastatur bedienen (`Ctrl+1` bis `Ctrl+4` oder `Ctrl+Tab` zum Seitenwechsel, Pfeiltasten sowie `PageUp` / `PageDown` zum Scrollen) und werden beim Verschieben auf Monitore mit anderer Skalierung sofort neu gezeichnet.
- `Ctrl+4` (Zwischenablage) wurde korrigiert, sodass ein etwas längeres Halten von `4` nach `Ctrl` das Öffnen des Zwischenablageverlaufs nicht mehr verhindert.

## v0.2.22

### Tiếng Việt

Gonavo giờ tìm được cả dấu trang trình duyệt và tìm thẳng trên YouTube, Google Maps, Wikipedia hoặc GitHub. Ctrl+C chép chính tệp hoặc thư mục đang chọn để dán vào nơi khác.

- Ctrl+C chép chính tệp hoặc thư mục đang chọn, dán được ngay vào File Explorer, email hay ứng dụng nhắn tin như Zalo. Menu chuột phải của tệp và thư mục có thêm mục Sao chép.
- Ở dòng web hoặc dấu trang, Ctrl+C chép địa chỉ; ở dòng máy tính, Ctrl+C chép kết quả. Khi đang bôi đen chữ trong ô tìm, Ctrl+C vẫn chép chữ như thường.
- Gõ `yt`, `maps`, `wiki` hoặc `gh`, một khoảng trắng rồi nội dung cần tìm để tìm thẳng trên YouTube, Google Maps, Wikipedia theo ngôn ngữ giao diện, hoặc GitHub.
- Dấu trang của Microsoft Edge, Google Chrome, Cốc Cốc, Brave và Vivaldi, ở mọi hồ sơ, hiện trong kết quả tìm và khớp theo tên hoặc địa chỉ. Gonavo đọc dấu trang ngay trên máy và không gửi đi đâu.
- Đường dẫn gõ vào ô tìm hiểu biến môi trường và thư mục người dùng, ví dụ `%appdata%`, `%temp%\logs` hay `~\Downloads`.

### English

Gonavo now finds your browser bookmarks and can search YouTube, Google Maps, Wikipedia or GitHub directly. Ctrl+C copies the selected file or folder itself, ready to paste anywhere.

- Ctrl+C copies the selected file or folder itself, ready to paste into File Explorer, an email or a chat app. The right-click menu for files and folders has a new Copy item.
- On a web or bookmark row, Ctrl+C copies the address; on a calculator row, it copies the result. With text selected in the search box, Ctrl+C copies that text as usual.
- Type `yt`, `maps`, `wiki` or `gh`, a space and your query to search YouTube, Google Maps, Wikipedia in the interface language, or GitHub directly.
- Bookmarks from Microsoft Edge, Google Chrome, Cốc Cốc, Brave and Vivaldi, in every profile, show up in search results, matched by title or address. Gonavo reads them on your PC and never sends them anywhere.
- Paths typed into the search box understand environment variables and your home folder, such as `%appdata%`, `%temp%\logs` or `~\Downloads`.

### 简体中文

Gonavo 现在可以找到浏览器书签，也能直接在 YouTube、Google Maps、Wikipedia 或 GitHub 上搜索。按 Ctrl+C 会复制所选文件或文件夹本身，方便粘贴到其他地方。

- 按 Ctrl+C 会复制所选文件或文件夹本身，可直接粘贴到文件资源管理器、电子邮件或聊天应用中。文件和文件夹的右键菜单新增了“复制”项。
- 在网页或书签行上，Ctrl+C 复制网址；在计算器行上，Ctrl+C 复制计算结果。如果在搜索框中选中了文字，Ctrl+C 仍照常复制这些文字。
- 输入 `yt`、`maps`、`wiki` 或 `gh`，再输入一个空格和要搜索的内容，即可直接在 YouTube、Google Maps、界面语言的 Wikipedia 或 GitHub 上搜索。
- Microsoft Edge、Google Chrome、Cốc Cốc、Brave 和 Vivaldi 所有配置文件中的书签都会出现在搜索结果中，可按标题或网址匹配。Gonavo 只在本机读取书签，不会发送到任何地方。
- 在搜索框中输入的路径支持环境变量和用户主文件夹，例如 `%appdata%`、`%temp%\logs` 或 `~\Downloads`。

### 日本語

ブラウザーのブックマークを検索できるようになり、YouTube、Google Maps、Wikipedia、GitHub で直接検索することもできます。Ctrl+C で、選択したファイルやフォルダーそのものをコピーしてほかの場所に貼り付けられます。

- Ctrl+C で、選択したファイルやフォルダーそのものをコピーし、エクスプローラー、メール、チャット アプリにそのまま貼り付けられます。ファイルとフォルダーの右クリック メニューに「コピー」が加わりました。
- Web やブックマークの行では Ctrl+C でアドレスを、電卓の行では計算結果をコピーします。検索ボックスで文字を選択しているときは、これまでどおりその文字をコピーします。
- `yt`、`maps`、`wiki`、`gh` のあとにスペースと検索語を入力すると、YouTube、Google Maps、表示言語の Wikipedia、GitHub で直接検索できます。
- Microsoft Edge、Google Chrome、Cốc Cốc、Brave、Vivaldi のすべてのプロファイルのブックマークが検索結果に表示され、タイトルやアドレスで見つかります。ブックマークは PC 上で読み取るだけで、どこにも送信されません。
- 検索ボックスに入力するパスで、環境変数とホーム フォルダーを使えます。例: `%appdata%`、`%temp%\logs`、`~\Downloads`。

### Русский

Gonavo теперь находит закладки браузеров и умеет искать прямо на YouTube, в Google Maps, Wikipedia или на GitHub. Ctrl+C копирует сам выбранный файл или папку, чтобы вставить их в другое место.

- Ctrl+C копирует сам выбранный файл или папку: их можно сразу вставить в Проводник, письмо или мессенджер. В контекстном меню файлов и папок появился пункт «Копировать».
- В строке веб-страницы или закладки Ctrl+C копирует адрес, а в строке калькулятора копирует результат. Если в поле поиска выделен текст, Ctrl+C, как и раньше, копирует этот текст.
- Введите `yt`, `maps`, `wiki` или `gh`, пробел и запрос, чтобы искать прямо на YouTube, в Google Maps, в Wikipedia на языке интерфейса или на GitHub.
- Закладки Microsoft Edge, Google Chrome, Cốc Cốc, Brave и Vivaldi из всех профилей появляются в результатах поиска и находятся по названию или адресу. Gonavo читает их только на этом компьютере и никуда не отправляет.
- Пути, введённые в поле поиска, понимают переменные среды и домашнюю папку, например `%appdata%`, `%temp%\logs` или `~\Downloads`.

### 한국어

Gonavo가 이제 브라우저 북마크를 찾고 YouTube, Google Maps, Wikipedia, GitHub에서 바로 검색할 수 있습니다. Ctrl+C를 누르면 선택한 파일이나 폴더 자체가 복사되어 다른 곳에 붙여 넣을 수 있습니다.

- Ctrl+C를 누르면 선택한 파일이나 폴더 자체가 복사되어 파일 탐색기, 이메일, 채팅 앱에 바로 붙여 넣을 수 있습니다. 파일과 폴더의 오른쪽 클릭 메뉴에 복사 항목이 추가되었습니다.
- 웹이나 북마크 행에서는 Ctrl+C가 주소를, 계산기 행에서는 결과를 복사합니다. 검색 상자에서 텍스트를 선택한 경우에는 전처럼 그 텍스트를 복사합니다.
- `yt`, `maps`, `wiki`, `gh` 뒤에 공백과 검색어를 입력하면 YouTube, Google Maps, 인터페이스 언어의 Wikipedia, GitHub에서 바로 검색합니다.
- Microsoft Edge, Google Chrome, Cốc Cốc, Brave, Vivaldi의 모든 프로필에 있는 북마크가 검색 결과에 나타나며 제목이나 주소로 찾을 수 있습니다. Gonavo는 북마크를 PC에서만 읽고 어디로도 보내지 않습니다.
- 검색 상자에 입력한 경로에서 환경 변수와 홈 폴더를 사용할 수 있습니다. 예: `%appdata%`, `%temp%\logs`, `~\Downloads`.

### Español

Gonavo ahora encuentra los marcadores del navegador y puede buscar directamente en YouTube, Google Maps, Wikipedia o GitHub. Ctrl+C copia el propio archivo o carpeta seleccionados para pegarlos en otro lugar.

- Ctrl+C copia el propio archivo o carpeta seleccionados, listos para pegar en el Explorador de archivos, un correo o una aplicación de chat. El menú contextual de archivos y carpetas incluye la nueva opción Copiar.
- En una fila web o de marcador, Ctrl+C copia la dirección; en una fila de la calculadora, copia el resultado. Si hay texto seleccionado en el cuadro de búsqueda, Ctrl+C copia ese texto como siempre.
- Basta con escribir `yt`, `maps`, `wiki` o `gh`, un espacio y la búsqueda para buscar directamente en YouTube, Google Maps, Wikipedia en el idioma de la interfaz o GitHub.
- Los marcadores de Microsoft Edge, Google Chrome, Cốc Cốc, Brave y Vivaldi, de todos los perfiles, aparecen en los resultados y se encuentran por título o dirección. Gonavo los lee en el propio equipo y nunca los envía a ningún sitio.
- Las rutas escritas en el cuadro de búsqueda admiten variables de entorno y la carpeta personal, como `%appdata%`, `%temp%\logs` o `~\Downloads`.

### Français

Gonavo trouve désormais les favoris du navigateur et peut lancer une recherche directement sur YouTube, Google Maps, Wikipedia ou GitHub. Ctrl+C copie le fichier ou le dossier sélectionné lui-même, prêt à être collé ailleurs.

- Ctrl+C copie le fichier ou le dossier sélectionné lui-même, prêt à être collé dans l’Explorateur de fichiers, un e-mail ou une application de messagerie. Le menu contextuel des fichiers et des dossiers propose un nouvel élément « Copier ».
- Sur une ligne web ou de favori, Ctrl+C copie l’adresse ; sur une ligne de calculatrice, il copie le résultat. Lorsque du texte est sélectionné dans la zone de recherche, Ctrl+C copie ce texte comme d’habitude.
- Saisissez `yt`, `maps`, `wiki` ou `gh`, un espace puis votre recherche pour chercher directement sur YouTube, Google Maps, Wikipedia dans la langue de l’interface, ou GitHub.
- Les favoris de Microsoft Edge, Google Chrome, Cốc Cốc, Brave et Vivaldi, dans tous les profils, apparaissent dans les résultats et sont trouvés par titre ou par adresse. Gonavo les lit sur votre PC et ne les envoie nulle part.
- Les chemins saisis dans la zone de recherche comprennent les variables d’environnement et le dossier personnel, par exemple `%appdata%`, `%temp%\logs` ou `~\Downloads`.

### Deutsch

Gonavo findet jetzt auch Browser-Lesezeichen und sucht direkt auf YouTube, in Google Maps, in Wikipedia oder auf GitHub. Ctrl+C kopiert die ausgewählte Datei oder den ausgewählten Ordner selbst, um sie an anderer Stelle einzufügen.

- Ctrl+C kopiert die ausgewählte Datei oder den ausgewählten Ordner selbst, bereit zum Einfügen in den Datei-Explorer, eine E-Mail oder eine Chat-App. Das Kontextmenü von Dateien und Ordnern hat den neuen Eintrag „Kopieren“.
- In einer Web- oder Lesezeichenzeile kopiert Ctrl+C die Adresse, in einer Rechnerzeile das Ergebnis. Ist im Suchfeld Text markiert, kopiert Ctrl+C wie gewohnt diesen Text.
- Mit `yt`, `maps`, `wiki` oder `gh`, einem Leerzeichen und dem Suchbegriff sucht Gonavo direkt auf YouTube, in Google Maps, in Wikipedia in der Sprache der Oberfläche oder auf GitHub.
- Lesezeichen aus Microsoft Edge, Google Chrome, Cốc Cốc, Brave und Vivaldi aus allen Profilen erscheinen in den Suchergebnissen und werden über Titel oder Adresse gefunden. Gonavo liest sie nur auf dem PC und sendet sie nirgendwohin.
- Im Suchfeld eingegebene Pfade verstehen Umgebungsvariablen und den Benutzerordner, zum Beispiel `%appdata%`, `%temp%\logs` oder `~\Downloads`.

## v0.2.21

### Tiếng Việt

Cài đặt có thêm trang Cập nhật, nơi mỗi phiên bản mới hiện kèm tóm tắt và danh sách thay đổi. Địa chỉ email trong trang Giới thiệu cũng có nút sao chép.

- Trang Cập nhật gom trạng thái kiểm tra, nút cài đặt và phần Có gì mới của phiên bản đang chờ cài hoặc phiên bản đang dùng.
- Mục Cập nhật ở thanh bên hiện chấm đỏ khi có phiên bản mới.
- Thông báo có bản mới hiện kèm tóm tắt nội dung cập nhật.
- Sau khi cập nhật xong, Gonavo tự mở trang Cập nhật để cho biết phiên bản vừa cài có gì mới.
- Nút Sao chép cạnh địa chỉ email giúp gửi góp ý từ Gmail hoặc dịch vụ thư trên web mà không phải mở Outlook.

### English

Settings has a new Updates page that shows a summary and a list of changes for every new version. The email address on the About page now has a copy button.

- The Updates page brings together the update status, the install button and the What's new notes for the pending or current version.
- The Updates item in the sidebar shows a red dot when a new version is available.
- The new-version notification now includes a short summary of the update.
- After an update finishes, Gonavo opens the Updates page to show what changed.
- A Copy button next to the email address makes it easy to send feedback from Gmail or any web mail service instead of Outlook.

### 简体中文

设置新增了“更新”页面，每个新版本都会显示摘要和更改列表。“关于”页面中的电子邮件地址旁也新增了复制按钮。

- “更新”页面集中显示更新状态、安装按钮，以及待安装版本或当前版本的新功能。
- 有新版本时，侧边栏中的“更新”项会显示红点。
- 新版本通知现在会附带更新内容的简短摘要。
- 更新完成后，Gonavo 会打开“更新”页面，介绍这次更新的变化。
- 电子邮件地址旁的“复制”按钮便于通过 Gmail 或其他网页邮箱发送反馈，无需打开 Outlook。

### 日本語

設定に「アップデート」ページが加わり、新しいバージョンごとに概要と変更点の一覧が表示されるようになりました。「情報」ページのメールアドレスの横にはコピーボタンが付きました。

- 「アップデート」ページでは、更新の状態、インストールボタン、インストール待ちのバージョンまたは現在のバージョンの新機能をまとめて確認できます。
- 新しいバージョンがあると、サイドバーの「アップデート」に赤い点が表示されます。
- 新バージョンの通知に、アップデート内容の短い概要が含まれるようになりました。
- アップデートが完了すると、Gonavo が「アップデート」ページを開いて変更点を表示します。
- メールアドレスの横にある「コピー」ボタンを使えば、Outlook を開かずに Gmail などの Web メールからフィードバックを送れます。

### Русский

В настройках появилась страница «Обновления»: для каждой новой версии на ней показываются краткое описание и список изменений. Рядом с адресом электронной почты на странице «О программе» появилась кнопка копирования.

- Страница «Обновления» объединяет состояние обновления, кнопку установки и раздел «Что нового» для версии, ожидающей установки, или для текущей версии.
- Когда доступна новая версия, у пункта «Обновления» на боковой панели появляется красная точка.
- Уведомление о новой версии теперь содержит краткое описание обновления.
- После завершения обновления Gonavo открывает страницу «Обновления», чтобы показать, что изменилось.
- Кнопка «Копировать» рядом с адресом электронной почты помогает отправить отзыв из Gmail или другой веб-почты, не открывая Outlook.

### 한국어

설정에 업데이트 페이지가 새로 생겨 새 버전마다 요약과 변경 사항 목록을 보여 줍니다. 정보 페이지의 이메일 주소 옆에는 복사 버튼이 추가되었습니다.

- 업데이트 페이지에서 업데이트 상태, 설치 버튼, 설치를 기다리는 버전이나 현재 버전의 새로운 기능을 한곳에서 볼 수 있습니다.
- 새 버전이 있으면 사이드바의 업데이트 항목에 빨간 점이 표시됩니다.
- 새 버전 알림에 업데이트 내용의 짧은 요약이 함께 표시됩니다.
- 업데이트가 끝나면 Gonavo가 업데이트 페이지를 열어 바뀐 내용을 보여 줍니다.
- 이메일 주소 옆의 복사 버튼을 사용하면 Outlook을 열지 않고도 Gmail 같은 웹 메일에서 피드백을 쉽게 보낼 수 있습니다.

### Español

La configuración incluye ahora una página Actualizaciones que muestra un resumen y la lista de cambios de cada versión nueva. La dirección de correo electrónico de la página Acerca de también tiene un botón para copiarla.

- La página Actualizaciones reúne el estado de la actualización, el botón de instalación y las novedades de la versión pendiente o de la versión actual.
- El elemento Actualizaciones de la barra lateral muestra un punto rojo cuando hay una versión nueva disponible.
- La notificación de nueva versión ahora incluye un breve resumen de la actualización.
- Cuando termina una actualización, Gonavo abre la página Actualizaciones para mostrar qué ha cambiado.
- El botón Copiar junto a la dirección de correo electrónico facilita enviar comentarios desde Gmail o cualquier otro correo web sin abrir Outlook.

### Français

Les paramètres comportent désormais une page « Mises à jour » qui affiche un résumé et la liste des changements de chaque nouvelle version. L’adresse e-mail de la page « À propos » dispose aussi d’un bouton de copie.

- La page « Mises à jour » regroupe l’état de la mise à jour, le bouton d’installation et les nouveautés de la version en attente ou de la version actuelle.
- L’élément « Mises à jour » de la barre latérale affiche un point rouge lorsqu’une nouvelle version est disponible.
- La notification de nouvelle version inclut désormais un court résumé de la mise à jour.
- Une fois la mise à jour terminée, Gonavo ouvre la page « Mises à jour » pour présenter les changements.
- Le bouton « Copier » à côté de l’adresse e-mail permet d’envoyer facilement un avis depuis Gmail ou un autre webmail, sans ouvrir Outlook.

### Deutsch

Die Einstellungen haben eine neue Seite „Updates“, die für jede neue Version eine Zusammenfassung und eine Liste der Änderungen zeigt. Neben der E-Mail-Adresse auf der Seite „Über“ gibt es jetzt eine Schaltfläche zum Kopieren.

- Die Seite „Updates“ bündelt den Update-Status, die Schaltfläche zum Installieren und die Neuerungen der ausstehenden oder der aktuellen Version.
- Der Eintrag „Updates“ in der Seitenleiste zeigt einen roten Punkt, wenn eine neue Version verfügbar ist.
- Die Benachrichtigung über eine neue Version enthält jetzt eine kurze Zusammenfassung des Updates.
- Nach Abschluss eines Updates öffnet Gonavo die Seite „Updates“ und zeigt, was sich geändert hat.
- Mit der Schaltfläche „Kopieren“ neben der E-Mail-Adresse lässt sich Feedback bequem über Gmail oder einen anderen Webmail-Dienst senden, ohne Outlook zu öffnen.
