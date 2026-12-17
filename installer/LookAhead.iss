; LookAhead PC sunucusu kurulum paketi (Inno Setup 6).
; Inno Setup 6.3+ gerekir. Derleme: scripts\build-installer.cmd  ->  dist\LookAhead-Setup-<sürüm>.exe

#ifndef AppVersion
  #define AppVersion "0.0.0"
#endif
#define AppName "LookAhead"
#define AppExe "lookahead-server.exe"
#define ReleaseDir "..\target\release"
#define FirewallRule "LookAhead Server"

[Setup]
; Sabit kalmalı: güncellemeler ve kaldırma bu kimlikle eşleşir.
AppId={{8F3A2C1E-6B4D-4E7A-9C2F-1D5E8B7A3F60}
AppName={#AppName}
AppVersion={#AppVersion}
AppVerName={#AppName} {#AppVersion}
AppPublisher={#AppName}
DefaultDirName={autopf}\{#AppName}
DisableProgramGroupPage=yes
PrivilegesRequired=admin
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0
OutputDir=..\dist
OutputBaseFilename=LookAhead-Setup-{#AppVersion}
SetupIconFile=..\assets\lookahead.ico
UninstallDisplayIcon={app}\{#AppExe}
UninstallDisplayName={#AppName}
WizardStyle=modern
Compression=lzma2
SolidCompression=yes
; Kendi süreçlerimizi PrepareToInstall'da kapatıyoruz; Restart Manager gerçek TrackIR'a dokunmasın.
CloseApplications=no

[Languages]
; İlk dil, Windows dili listede yoksa seçilen dildir.
Name: "english"; MessagesFile: "compiler:Default.isl"
Name: "turkish"; MessagesFile: "compiler:Languages\Turkish.isl"
Name: "french"; MessagesFile: "compiler:Languages\French.isl"
Name: "german"; MessagesFile: "compiler:Languages\German.isl"
Name: "spanish"; MessagesFile: "compiler:Languages\Spanish.isl"
Name: "czech"; MessagesFile: "compiler:Languages\Czech.isl"
Name: "danish"; MessagesFile: "compiler:Languages\Danish.isl"
Name: "latamspanish"; MessagesFile: "compiler:Languages\Spanish.isl"
Name: "italian"; MessagesFile: "compiler:Languages\Italian.isl"
Name: "hungarian"; MessagesFile: "compiler:Languages\Hungarian.isl"
Name: "dutch"; MessagesFile: "compiler:Languages\Dutch.isl"
Name: "norwegian"; MessagesFile: "compiler:Languages\Norwegian.isl"
Name: "polish"; MessagesFile: "compiler:Languages\Polish.isl"
Name: "brazilianportuguese"; MessagesFile: "compiler:Languages\BrazilianPortuguese.isl"
Name: "slovak"; MessagesFile: "compiler:Languages\Slovak.isl"
Name: "finnish"; MessagesFile: "compiler:Languages\Finnish.isl"
Name: "russian"; MessagesFile: "compiler:Languages\Russian.isl"
Name: "ukrainian"; MessagesFile: "compiler:Languages\Ukrainian.isl"
Name: "japanese"; MessagesFile: "compiler:Languages\Japanese.isl"
Name: "korean"; MessagesFile: "compiler:Languages\Korean.isl"
; Her Inno Setup 6 sürümünde bulunmayanlar depoda durur.
Name: "indonesian"; MessagesFile: "languages\Indonesian.isl"
Name: "romanian"; MessagesFile: "languages\Romanian.isl"
Name: "swedish"; MessagesFile: "languages\Swedish.isl"
Name: "vietnamese"; MessagesFile: "languages\Vietnamese.isl"
Name: "chinesesimplified"; MessagesFile: "languages\ChineseSimplified.isl"

[LangOptions]
; Spanish.isl İspanya içindir; aynı dosya burada Latin Amerika (es-MX) için kullanılıyor.
latamspanish.LanguageName=Español (Latinoamérica)
latamspanish.LanguageID=$080A

[CustomMessages]
turkish.TaskAutostart=Windows açılınca LookAhead'i görev çubuğu tepsisinde başlat
english.TaskAutostart=Start LookAhead in the system tray when Windows starts
french.TaskAutostart=Lancer LookAhead dans la zone de notification au démarrage de Windows
german.TaskAutostart=LookAhead beim Windows-Start im Infobereich starten
spanish.TaskAutostart=Iniciar LookAhead en la bandeja del sistema al arrancar Windows
indonesian.TaskAutostart=Jalankan LookAhead di system tray saat Windows dimulai
czech.TaskAutostart=Spouštět LookAhead v oznamovací oblasti při startu Windows
danish.TaskAutostart=Start LookAhead i meddelelsesområdet, når Windows starter
latamspanish.TaskAutostart=Iniciar LookAhead en la bandeja del sistema al iniciar Windows
italian.TaskAutostart=Avvia LookAhead nell'area di notifica all'avvio di Windows
hungarian.TaskAutostart=A LookAhead indítása a tálca értesítési területén a Windows indulásakor
dutch.TaskAutostart=LookAhead in het systeemvak starten wanneer Windows start
norwegian.TaskAutostart=Start LookAhead i systemstatusfeltet når Windows starter
polish.TaskAutostart=Uruchamiaj LookAhead w zasobniku systemowym przy starcie systemu Windows
brazilianportuguese.TaskAutostart=Iniciar o LookAhead na bandeja do sistema quando o Windows iniciar
romanian.TaskAutostart=Pornește LookAhead în zona de notificare la pornirea Windows
slovak.TaskAutostart=Spúšťať LookAhead v oblasti oznámení pri štarte Windows
finnish.TaskAutostart=Käynnistä LookAhead ilmaisinalueelle Windowsin käynnistyessä
swedish.TaskAutostart=Starta LookAhead i meddelandefältet när Windows startar
vietnamese.TaskAutostart=Khởi động LookAhead ở khay hệ thống khi Windows khởi động
russian.TaskAutostart=Запускать LookAhead в области уведомлений при старте Windows
ukrainian.TaskAutostart=Запускати LookAhead в області сповіщень під час запуску Windows
japanese.TaskAutostart=Windowsの起動時にLookAheadをシステムトレイで起動する
chinesesimplified.TaskAutostart=Windows 启动时在系统托盘中启动 LookAhead
korean.TaskAutostart=Windows 시작 시 시스템 트레이에서 LookAhead 실행

turkish.TaskHud=HUD telemetri eklentisini Euro Truck Simulator 2 / American Truck Simulator'a kur
english.TaskHud=Install the HUD telemetry plugin into Euro Truck Simulator 2 / American Truck Simulator
french.TaskHud=Installer le plugin de télémétrie HUD dans Euro Truck Simulator 2 / American Truck Simulator
german.TaskHud=HUD-Telemetrie-Plugin in Euro Truck Simulator 2 / American Truck Simulator installieren
spanish.TaskHud=Instalar el plugin de telemetría HUD en Euro Truck Simulator 2 / American Truck Simulator
indonesian.TaskHud=Pasang plugin telemetri HUD ke Euro Truck Simulator 2 / American Truck Simulator
czech.TaskHud=Nainstalovat plugin telemetrie HUD do Euro Truck Simulator 2 / American Truck Simulator
danish.TaskHud=Installer HUD-telemetripluginet i Euro Truck Simulator 2 / American Truck Simulator
latamspanish.TaskHud=Instalar el plugin de telemetría del HUD en Euro Truck Simulator 2 / American Truck Simulator
italian.TaskHud=Installa il plugin di telemetria HUD in Euro Truck Simulator 2 / American Truck Simulator
hungarian.TaskHud=A HUD-telemetria bővítmény telepítése ide: Euro Truck Simulator 2 / American Truck Simulator
dutch.TaskHud=De HUD-telemetrieplug-in installeren in Euro Truck Simulator 2 / American Truck Simulator
norwegian.TaskHud=Installer HUD-telemetritillegget i Euro Truck Simulator 2 / American Truck Simulator
polish.TaskHud=Zainstaluj wtyczkę telemetrii HUD w Euro Truck Simulator 2 / American Truck Simulator
brazilianportuguese.TaskHud=Instalar o plugin de telemetria do HUD no Euro Truck Simulator 2 / American Truck Simulator
romanian.TaskHud=Instalează pluginul de telemetrie HUD în Euro Truck Simulator 2 / American Truck Simulator
slovak.TaskHud=Nainštalovať plugin telemetrie HUD do Euro Truck Simulator 2 / American Truck Simulator
finnish.TaskHud=Asenna HUD-telemetrialisäosa peleihin Euro Truck Simulator 2 / American Truck Simulator
swedish.TaskHud=Installera HUD-telemetritillägget i Euro Truck Simulator 2 / American Truck Simulator
vietnamese.TaskHud=Cài plugin dữ liệu HUD vào Euro Truck Simulator 2 / American Truck Simulator
russian.TaskHud=Установить плагин телеметрии HUD в Euro Truck Simulator 2 / American Truck Simulator
ukrainian.TaskHud=Установити плагін телеметрії HUD у Euro Truck Simulator 2 / American Truck Simulator
japanese.TaskHud=HUDテレメトリプラグインをEuro Truck Simulator 2 / American Truck Simulatorにインストールする
chinesesimplified.TaskHud=将 HUD 遥测插件安装到 Euro Truck Simulator 2 / American Truck Simulator
korean.TaskHud=Euro Truck Simulator 2 / American Truck Simulator에 HUD 텔레메트리 플러그인 설치

turkish.GameRunning=Lütfen önce Euro Truck Simulator 2 ve American Truck Simulator'ı kapatın, sonra tekrar deneyin.
english.GameRunning=Please close Euro Truck Simulator 2 and American Truck Simulator first, then try again.
french.GameRunning=Fermez d'abord Euro Truck Simulator 2 et American Truck Simulator, puis réessayez.
german.GameRunning=Bitte schließen Sie zuerst Euro Truck Simulator 2 und American Truck Simulator und versuchen Sie es dann erneut.
spanish.GameRunning=Cierre primero Euro Truck Simulator 2 y American Truck Simulator y vuelva a intentarlo.
indonesian.GameRunning=Tutup Euro Truck Simulator 2 dan American Truck Simulator terlebih dahulu, lalu coba lagi.
czech.GameRunning=Nejprve zavřete Euro Truck Simulator 2 a American Truck Simulator a zkuste to znovu.
danish.GameRunning=Luk først Euro Truck Simulator 2 og American Truck Simulator, og prøv derefter igen.
latamspanish.GameRunning=Primero cierre Euro Truck Simulator 2 y American Truck Simulator, y vuelva a intentarlo.
italian.GameRunning=Chiudi prima Euro Truck Simulator 2 e American Truck Simulator, poi riprova.
hungarian.GameRunning=Először zárja be ezeket: Euro Truck Simulator 2, American Truck Simulator, majd próbálja újra.
dutch.GameRunning=Sluit eerst Euro Truck Simulator 2 en American Truck Simulator en probeer het daarna opnieuw.
norwegian.GameRunning=Lukk Euro Truck Simulator 2 og American Truck Simulator først, og prøv deretter på nytt.
polish.GameRunning=Najpierw zamknij Euro Truck Simulator 2 i American Truck Simulator, a potem spróbuj ponownie.
brazilianportuguese.GameRunning=Feche primeiro o Euro Truck Simulator 2 e o American Truck Simulator e tente novamente.
romanian.GameRunning=Închideți mai întâi Euro Truck Simulator 2 și American Truck Simulator, apoi încercați din nou.
slovak.GameRunning=Najprv zatvorte Euro Truck Simulator 2 a American Truck Simulator a skúste to znova.
finnish.GameRunning=Sulje ensin Euro Truck Simulator 2 ja American Truck Simulator ja yritä sitten uudelleen.
swedish.GameRunning=Stäng först Euro Truck Simulator 2 och American Truck Simulator och försök sedan igen.
vietnamese.GameRunning=Vui lòng đóng Euro Truck Simulator 2 và American Truck Simulator trước, rồi thử lại.
russian.GameRunning=Сначала закройте Euro Truck Simulator 2 и American Truck Simulator, затем повторите попытку.
ukrainian.GameRunning=Спочатку закрийте Euro Truck Simulator 2 і American Truck Simulator, а потім спробуйте ще раз.
japanese.GameRunning=先にEuro Truck Simulator 2とAmerican Truck Simulatorを終了してから、もう一度お試しください。
chinesesimplified.GameRunning=请先关闭 Euro Truck Simulator 2 和 American Truck Simulator，然后重试。
korean.GameRunning=먼저 Euro Truck Simulator 2와 American Truck Simulator를 종료한 후 다시 시도하세요.

turkish.NoGameFound=Steam'de ETS2 veya ATS bulunamadı, HUD eklentisi kurulmadı.%n%nOyun başka bir yerdeyse şu dosyayı oyunun bin\win_x64\plugins klasörüne kopyalayın:%n%1
english.NoGameFound=ETS2 or ATS was not found in Steam, so the HUD plugin was not installed.%n%nIf the game is elsewhere, copy this file into the game's bin\win_x64\plugins folder:%n%1
french.NoGameFound=ETS2 ou ATS est introuvable dans Steam, le plugin HUD n'a donc pas été installé.%n%nSi le jeu est ailleurs, copiez ce fichier dans le dossier bin\win_x64\plugins du jeu :%n%1
german.NoGameFound=ETS2 oder ATS wurde in Steam nicht gefunden, daher wurde das HUD-Plugin nicht installiert.%n%nWenn das Spiel woanders liegt, kopieren Sie diese Datei in den Ordner bin\win_x64\plugins des Spiels:%n%1
spanish.NoGameFound=No se encontró ETS2 ni ATS en Steam, así que el plugin HUD no se instaló.%n%nSi el juego está en otra ubicación, copie este archivo en la carpeta bin\win_x64\plugins del juego:%n%1
indonesian.NoGameFound=ETS2 atau ATS tidak ditemukan di Steam, jadi plugin HUD tidak dipasang.%n%nJika game berada di tempat lain, salin file ini ke folder bin\win_x64\plugins milik game:%n%1
czech.NoGameFound=ETS2 ani ATS nebyly ve službě Steam nalezeny, plugin HUD proto nebyl nainstalován.%n%nPokud je hra jinde, zkopírujte tento soubor do složky bin\win_x64\plugins ve hře:%n%1
danish.NoGameFound=ETS2 eller ATS blev ikke fundet i Steam, så HUD-pluginet blev ikke installeret.%n%nHvis spillet ligger et andet sted, skal du kopiere denne fil til spillets mappe bin\win_x64\plugins:%n%1
latamspanish.NoGameFound=No se encontró ETS2 ni ATS en Steam, así que el plugin del HUD no se instaló.%n%nSi el juego está en otra ubicación, copie este archivo en la carpeta bin\win_x64\plugins del juego:%n%1
italian.NoGameFound=ETS2 o ATS non è stato trovato in Steam, quindi il plugin HUD non è stato installato.%n%nSe il gioco si trova altrove, copia questo file nella cartella bin\win_x64\plugins del gioco:%n%1
hungarian.NoGameFound=Az ETS2 vagy az ATS nem található a Steamben, ezért a HUD bővítmény nem lett telepítve.%n%nHa a játék máshol van, másolja ezt a fájlt a játék bin\win_x64\plugins mappájába:%n%1
dutch.NoGameFound=ETS2 of ATS is niet gevonden in Steam, dus de HUD-plug-in is niet geïnstalleerd.%n%nStaat het spel ergens anders, kopieer dit bestand dan naar de map bin\win_x64\plugins van het spel:%n%1
norwegian.NoGameFound=Fant ikke ETS2 eller ATS i Steam, så HUD-tillegget ble ikke installert.%n%nHvis spillet ligger et annet sted, kopierer du denne filen til spillets mappe bin\win_x64\plugins:%n%1
polish.NoGameFound=Nie znaleziono ETS2 ani ATS w Steam, więc wtyczka HUD nie została zainstalowana.%n%nJeśli gra jest w innym miejscu, skopiuj ten plik do folderu bin\win_x64\plugins gry:%n%1
brazilianportuguese.NoGameFound=O ETS2 ou o ATS não foi encontrado na Steam, então o plugin do HUD não foi instalado.%n%nSe o jogo estiver em outro lugar, copie este arquivo para a pasta bin\win_x64\plugins do jogo:%n%1
romanian.NoGameFound=ETS2 sau ATS nu a fost găsit în Steam, așa că pluginul HUD nu a fost instalat.%n%nDacă jocul este în altă parte, copiați acest fișier în dosarul bin\win_x64\plugins al jocului:%n%1
slovak.NoGameFound=ETS2 ani ATS sa v službe Steam nenašli, plugin HUD preto nebol nainštalovaný.%n%nAk je hra inde, skopírujte tento súbor do priečinka bin\win_x64\plugins v hre:%n%1
finnish.NoGameFound=ETS2:ta tai ATS:ää ei löytynyt Steamista, joten HUD-lisäosaa ei asennettu.%n%nJos peli on muualla, kopioi tämä tiedosto pelin kansioon bin\win_x64\plugins:%n%1
swedish.NoGameFound=ETS2 eller ATS hittades inte i Steam, så HUD-tillägget installerades inte.%n%nOm spelet finns någon annanstans kopierar du den här filen till spelets mapp bin\win_x64\plugins:%n%1
vietnamese.NoGameFound=Không tìm thấy ETS2 hoặc ATS trong Steam nên plugin HUD chưa được cài.%n%nNếu trò chơi ở nơi khác, hãy chép tệp này vào thư mục bin\win_x64\plugins của trò chơi:%n%1
russian.NoGameFound=ETS2 или ATS не найдены в Steam, поэтому плагин HUD не установлен.%n%nЕсли игра находится в другом месте, скопируйте этот файл в папку bin\win_x64\plugins игры:%n%1
ukrainian.NoGameFound=ETS2 або ATS не знайдено у Steam, тому плагін HUD не встановлено.%n%nЯкщо гра розташована в іншому місці, скопіюйте цей файл до папки bin\win_x64\plugins гри:%n%1
japanese.NoGameFound=SteamでETS2またはATSが見つからなかったため、HUDプラグインはインストールされませんでした。%n%nゲームが別の場所にある場合は、このファイルをゲームのbin\win_x64\pluginsフォルダーにコピーしてください:%n%1
chinesesimplified.NoGameFound=在 Steam 中未找到 ETS2 或 ATS，因此未安装 HUD 插件。%n%n如果游戏在其他位置，请将此文件复制到游戏的 bin\win_x64\plugins 文件夹：%n%1
korean.NoGameFound=Steam에서 ETS2 또는 ATS를 찾지 못해 HUD 플러그인을 설치하지 않았습니다.%n%n게임이 다른 위치에 있다면 이 파일을 게임의 bin\win_x64\plugins 폴더에 복사하세요:%n%1

turkish.SdkNotice=Oyun her açılışta "SDK eklentisi kullanılıyor" uyarısı gösterecek; Tamam deyin. Bu, HUD eklentisinin yüklendiğini gösterir.
english.SdkNotice=The game will show an "SDK plugin in use" notice on every start; press OK. It means the HUD plugin loaded.
french.SdkNotice=Le jeu affichera à chaque démarrage un avis « plugin SDK utilisé » ; cliquez sur OK. Cela signifie que le plugin HUD est chargé.
german.SdkNotice=Das Spiel zeigt bei jedem Start einen Hinweis „SDK-Plugin wird verwendet“; klicken Sie auf OK. Das bedeutet, dass das HUD-Plugin geladen wurde.
spanish.SdkNotice=El juego mostrará en cada inicio un aviso de «plugin SDK en uso»; pulse Aceptar. Significa que el plugin HUD se ha cargado.
indonesian.SdkNotice=Game akan menampilkan pemberitahuan "plugin SDK sedang digunakan" setiap kali dimulai; tekan OK. Itu berarti plugin HUD sudah dimuat.
czech.SdkNotice=Hra při každém spuštění zobrazí upozornění na používaný plugin SDK; stiskněte OK. Znamená to, že se plugin HUD načetl.
danish.SdkNotice=Spillet viser en meddelelse om, at et SDK-plugin er i brug, hver gang det starter; tryk på OK. Det betyder, at HUD-pluginet er indlæst.
latamspanish.SdkNotice=El juego mostrará un aviso de "plugin SDK en uso" cada vez que se inicie; presione Aceptar. Significa que el plugin del HUD se cargó.
italian.SdkNotice=A ogni avvio il gioco mostrerà un avviso sul plugin SDK in uso; premi OK. Significa che il plugin HUD è stato caricato.
hungarian.SdkNotice=A játék minden indításkor jelzi, hogy SDK bővítmény van használatban; nyomja meg az OK gombot. Ez azt jelenti, hogy a HUD bővítmény betöltődött.
dutch.SdkNotice=Het spel toont bij elke start een melding dat een SDK-plug-in in gebruik is; klik op OK. Dit betekent dat de HUD-plug-in is geladen.
norwegian.SdkNotice=Spillet viser et varsel om at et SDK-tillegg er i bruk hver gang det starter; trykk på OK. Det betyr at HUD-tillegget er lastet inn.
polish.SdkNotice=Przy każdym uruchomieniu gra pokaże komunikat o używanej wtyczce SDK; naciśnij OK. Oznacza to, że wtyczka HUD została wczytana.
brazilianportuguese.SdkNotice=O jogo mostrará um aviso de "plugin SDK em uso" sempre que for iniciado; pressione OK. Isso significa que o plugin do HUD foi carregado.
romanian.SdkNotice=La fiecare pornire, jocul va afișa un avertisment că este folosit un plugin SDK; apăsați OK. Înseamnă că pluginul HUD s-a încărcat.
slovak.SdkNotice=Hra pri každom spustení zobrazí upozornenie na používaný plugin SDK; stlačte OK. Znamená to, že sa plugin HUD načítal.
finnish.SdkNotice=Peli näyttää jokaisella käynnistyksellä ilmoituksen käytössä olevasta SDK-lisäosasta; paina OK. Se tarkoittaa, että HUD-lisäosa on ladattu.
swedish.SdkNotice=Spelet visar ett meddelande om att ett SDK-tillägg används varje gång det startar; tryck på OK. Det betyder att HUD-tillägget har lästs in.
vietnamese.SdkNotice=Mỗi lần khởi động, trò chơi sẽ hiện thông báo đang dùng plugin SDK; hãy nhấn OK. Điều đó nghĩa là plugin HUD đã được nạp.
russian.SdkNotice=При каждом запуске игра будет показывать уведомление об использовании плагина SDK; нажмите OK. Это значит, что плагин HUD загружен.
ukrainian.SdkNotice=Під час кожного запуску гра показуватиме сповіщення про використання плагіна SDK; натисніть OK. Це означає, що плагін HUD завантажено.
japanese.SdkNotice=ゲームを起動するたびに、SDKプラグインを使用中という通知が表示されます。OKを押してください。HUDプラグインが読み込まれたことを示しています。
chinesesimplified.SdkNotice=游戏每次启动时都会提示正在使用 SDK 插件，请点击“确定”。这表示 HUD 插件已加载。
korean.SdkNotice=게임을 시작할 때마다 SDK 플러그인 사용 중 알림이 표시됩니다. 확인을 누르세요. HUD 플러그인이 로드되었다는 뜻입니다.

turkish.LaunchApp=LookAhead'i şimdi başlat
english.LaunchApp=Start LookAhead now
french.LaunchApp=Lancer LookAhead maintenant
german.LaunchApp=LookAhead jetzt starten
spanish.LaunchApp=Iniciar LookAhead ahora
indonesian.LaunchApp=Jalankan LookAhead sekarang
czech.LaunchApp=Spustit LookAhead nyní
danish.LaunchApp=Start LookAhead nu
latamspanish.LaunchApp=Iniciar LookAhead ahora
italian.LaunchApp=Avvia LookAhead ora
hungarian.LaunchApp=A LookAhead indítása most
dutch.LaunchApp=LookAhead nu starten
norwegian.LaunchApp=Start LookAhead nå
polish.LaunchApp=Uruchom LookAhead teraz
brazilianportuguese.LaunchApp=Iniciar o LookAhead agora
romanian.LaunchApp=Pornește LookAhead acum
slovak.LaunchApp=Spustiť LookAhead teraz
finnish.LaunchApp=Käynnistä LookAhead nyt
swedish.LaunchApp=Starta LookAhead nu
vietnamese.LaunchApp=Khởi động LookAhead ngay
russian.LaunchApp=Запустить LookAhead сейчас
ukrainian.LaunchApp=Запустити LookAhead зараз
japanese.LaunchApp=LookAheadを今すぐ起動する
chinesesimplified.LaunchApp=立即启动 LookAhead
korean.LaunchApp=지금 LookAhead 실행

[Tasks]
Name: "autostart"; Description: "{cm:TaskAutostart}"
Name: "hudplugin"; Description: "{cm:TaskHud}"
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[Files]
Source: "..\THIRD-PARTY-LICENSES.txt"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#ReleaseDir}\{#AppExe}"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#ReleaseDir}\NPClient64.dll"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#ReleaseDir}\TrackIR.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#ReleaseDir}\lookahead_telemetry.dll"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\{#AppName}"; Filename: "{app}\{#AppExe}"
Name: "{autodesktop}\{#AppName}"; Filename: "{app}\{#AppExe}"; Tasks: desktopicon

[Registry]
; Uygulamanın kendi "Windows ile başlat" anahtarıyla aynı değer.
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: string; ValueName: "LookAhead"; ValueData: """{app}\{#AppExe}"" --tray"; Tasks: autostart

[Run]
; Telefon UDP/TCP 4242'ye bağlanır. Ev Wi-Fi'ı çoğu zaman "Ortak" ağ olarak kayıtlı olduğu için profile=any.
Filename: "{sys}\netsh.exe"; Parameters: "advfirewall firewall delete rule name=""{#FirewallRule}"""; Flags: runhidden waituntilterminated
Filename: "{sys}\netsh.exe"; Parameters: "advfirewall firewall add rule name=""{#FirewallRule}"" dir=in action=allow program=""{app}\{#AppExe}"" protocol=UDP localport=4242 profile=any"; Flags: runhidden waituntilterminated
Filename: "{sys}\netsh.exe"; Parameters: "advfirewall firewall add rule name=""{#FirewallRule}"" dir=in action=allow program=""{app}\{#AppExe}"" protocol=TCP localport=4242 profile=any"; Flags: runhidden waituntilterminated
Filename: "{app}\{#AppExe}"; Description: "{cm:LaunchApp}"; Flags: nowait postinstall skipifsilent runasoriginaluser

[UninstallRun]
Filename: "{sys}\netsh.exe"; Parameters: "advfirewall firewall delete rule name=""{#FirewallRule}"""; Flags: runhidden waituntilterminated; RunOnceId: "DeleteFirewallRule"

[UninstallDelete]
Type: files; Name: "{app}\plugins.txt"

[Code]
const
  NPKey = 'Software\NaturalPoint\NATURALPOINT\NPClient Location';
  BackupKey = 'Software\LookAhead';
  BackupValue = 'PreviousNPClientPath';
  RunKey = 'Software\Microsoft\Windows\CurrentVersion\Run';
  PluginFile = 'lookahead_telemetry.dll';

function IsProcessRunning(ExeName: String): Boolean;
var
  ResultCode: Integer;
begin
  Result := Exec(ExpandConstant('{cmd}'),
    '/C tasklist /FI "IMAGENAME eq ' + ExeName + '" /NH | find /I "' + ExeName + '" >NUL',
    '', SW_HIDE, ewWaitUntilTerminated, ResultCode) and (ResultCode = 0);
end;

function GameRunning: Boolean;
begin
  Result := IsProcessRunning('eurotrucks2.exe') or IsProcessRunning('amtrucks.exe');
end;

{ Stops the server (any install location) and only our dummy TrackIR.exe, never a real TrackIR. }
procedure StopOurProcesses;
var
  ResultCode: Integer;
begin
  Exec('powershell.exe',
    '-NoProfile -ExecutionPolicy Bypass -Command "' +
    'Get-Process lookahead-server -ErrorAction SilentlyContinue | Stop-Process -Force; ' +
    'Get-Process TrackIR -ErrorAction SilentlyContinue | ' +
    'Where-Object { $_.Path -and $_.Path -like ''*\LookAhead\TrackIR.exe'' } | Stop-Process -Force"',
    '', SW_HIDE, ewWaitUntilTerminated, ResultCode);
end;

procedure AddLibrary(var Libs: TArrayOfString; Path: String);
var
  i: Integer;
begin
  StringChangeEx(Path, '/', '\', True);
  Path := RemoveBackslash(Path);
  if Path = '' then exit;
  for i := 0 to GetArrayLength(Libs) - 1 do
    if CompareText(Libs[i], Path) = 0 then exit;
  SetArrayLength(Libs, GetArrayLength(Libs) + 1);
  Libs[GetArrayLength(Libs) - 1] := Path;
end;

{ Steam's own folder plus every library listed in steamapps\libraryfolders.vdf. }
function SteamLibraries: TArrayOfString;
var
  SteamPath, Line, Value: String;
  Lines, Libs: TArrayOfString;
  i: Integer;
begin
  SetArrayLength(Libs, 0);
  if RegQueryStringValue(HKCU, 'Software\Valve\Steam', 'SteamPath', SteamPath) or
     RegQueryStringValue(HKLM, 'SOFTWARE\WOW6432Node\Valve\Steam', 'InstallPath', SteamPath) then
  begin
    AddLibrary(Libs, SteamPath);
    if LoadStringsFromFile(AddBackslash(SteamPath) + 'steamapps\libraryfolders.vdf', Lines) then
      for i := 0 to GetArrayLength(Lines) - 1 do
      begin
        Line := Trim(Lines[i]);
        if Pos('"path"', Line) = 1 then
        begin
          Value := Trim(Copy(Line, 7, Length(Line)));
          if (Length(Value) >= 2) and (Value[1] = '"') and (Value[Length(Value)] = '"') then
          begin
            Value := Copy(Value, 2, Length(Value) - 2);
            StringChangeEx(Value, '\\', '\', True);
            AddLibrary(Libs, Value);
          end;
        end;
      end;
  end;
  Result := Libs;
end;

{ Copies the plugin into each found game and records the copies for the uninstaller. }
procedure InstallHudPlugin;
var
  Libs, Copied: TArrayOfString;
  Games: array[0..1] of String;
  i, g: Integer;
  GameDir, PluginDir: String;
begin
  Games[0] := 'Euro Truck Simulator 2';
  Games[1] := 'American Truck Simulator';
  Libs := SteamLibraries;
  SetArrayLength(Copied, 0);
  for i := 0 to GetArrayLength(Libs) - 1 do
    for g := 0 to 1 do
    begin
      GameDir := Libs[i] + '\steamapps\common\' + Games[g];
      if DirExists(GameDir + '\bin\win_x64') then
      begin
        PluginDir := GameDir + '\bin\win_x64\plugins';
        ForceDirectories(PluginDir);
        if FileCopy(ExpandConstant('{app}\') + PluginFile, PluginDir + '\' + PluginFile, False) then
        begin
          SetArrayLength(Copied, GetArrayLength(Copied) + 1);
          Copied[GetArrayLength(Copied) - 1] := PluginDir + '\' + PluginFile;
          Log('HUD eklentisi kuruldu: ' + PluginDir);
        end else
          Log('HUD eklentisi kopyalanamadı: ' + PluginDir);
      end;
    end;
  SaveStringsToFile(ExpandConstant('{app}\plugins.txt'), Copied, False);
  if not WizardSilent then
  begin
    if GetArrayLength(Copied) = 0 then
      MsgBox(FmtMessage(CustomMessage('NoGameFound'), [ExpandConstant('{app}\') + PluginFile]), mbInformation, MB_OK)
    else
      MsgBox(CustomMessage('SdkNotice'), mbInformation, MB_OK);
  end;
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
begin
  Result := '';
  { The game keeps NPClient64.dll and the plugin locked while running. }
  if GameRunning then
  begin
    Result := CustomMessage('GameRunning');
    exit;
  end;
  StopOurProcesses;
end;

procedure CurStepChanged(CurStep: TSetupStep);
begin
  if (CurStep = ssPostInstall) and WizardIsTaskSelected('hudplugin') then
    InstallHudPlugin;
end;

function InitializeUninstall: Boolean;
begin
  Result := True;
  while GameRunning do
  begin
    if MsgBox(CustomMessage('GameRunning'), mbError, MB_RETRYCANCEL) = IDCANCEL then
    begin
      Result := False;
      exit;
    end;
  end;
end;

procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
var
  Lines: TArrayOfString;
  i: Integer;
  Current, Previous: String;
begin
  if CurUninstallStep <> usUninstall then exit;
  StopOurProcesses;

  if LoadStringsFromFile(ExpandConstant('{app}\plugins.txt'), Lines) then
    for i := 0 to GetArrayLength(Lines) - 1 do
      if Lines[i] <> '' then
        DeleteFile(Lines[i]);

  { Set by the installer task or by the app's own "Windows ile başlat" switch. }
  RegDeleteValue(HKCU, RunKey, 'LookAhead');

  { Give the TrackIR redirect back to whoever had it before (e.g. opentrack). }
  if RegQueryStringValue(HKCU, NPKey, 'Path', Current) and
     (CompareText(RemoveBackslash(Current), RemoveBackslash(ExpandConstant('{app}'))) = 0) then
  begin
    if RegQueryStringValue(HKCU, BackupKey, BackupValue, Previous) and (Previous <> '') then
      RegWriteStringValue(HKCU, NPKey, 'Path', Previous)
    else
      RegDeleteValue(HKCU, NPKey, 'Path');
  end;
  RegDeleteKeyIncludingSubkeys(HKCU, BackupKey);
end;
