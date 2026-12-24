<p align="center">
  <img src="../../app/assets/nekodrop.png" width="128" alt="nekodrop">
</p>

<h1 align="center">nekodrop</h1>

<p align="center"><a href="../wiki/MCP-en.md">MCP · v3.4.1 Preview</a></p>

<p align="center">
  <b>AirDrop natif sur Windows via la carte Wi-Fi intégrée de votre PC portable tout en restant connecté —<br>plus OPPO Share, Xiaomi Share, Google Quick Share, Huawei Share, LocalSend et relais inter-écosystèmes par règles.</b><br>
  Sans clé USB, sans désactiver Secure Boot, sans VM Linux et sans Mac.
</p>

<p align="center">
  <a href="../../README.md">English</a> · <a href="README.zh-CN.md">简体中文</a> · <a href="README.zh-Hant.md">繁體中文</a> · <a href="README.ja.md">日本語</a> · <a href="README.ko.md">한국어</a> · <b>Français</b> · <a href="README.es.md">Español</a> · <a href="README.ru.md">Русский</a> · <a href="README.uk.md">Українська</a>
</p>

<p align="center">
  <a href="https://nekodrop.studiozhe.com/">Site officiel</a> · <a href="../../../../releases/latest">Télécharger</a> · <a href="../ARCHITECTURE.md">Architecture</a> · <a href="../COMPATIBILITY.md">Compatibilité cartes</a> · <a href="#adapter-votre-carte-wi-fi">Adapter votre carte Wi-Fi</a> · <a href="../SPONSOR.md">Aide matérielle</a> · <a href="../../CHANGELOG.md">Journal des modifications</a>
</p>

<p align="center">
  <img alt="platform" src="../badges/platform.svg">
  <img alt="speed" src="../badges/speed.svg">
  <img alt="card" src="../badges/card.svg">
  <br>
  <img alt="protocols" src="../badges/protocols.svg">
  <img alt="license" src="https://img.shields.io/badge/license-GPL--2.0-0d9488?style=flat&labelColor=18181b&logo=gnu&logoColor=white">
  <br>
  <a href="#communauté"><img alt="QQ Group 1137780084" src="https://img.shields.io/badge/QQ%20Group-1137780084-6366f1?style=flat&labelColor=18181b&logo=qq&logoColor=white"></a>
  <a href="https://olud.ai/project/zheznanohana-nekodrop.html" target="_blank" rel="noopener noreferrer"><img alt="olud.ai" src="https://olud.ai/badge.php?tool=zheznanohana-nekodrop" height="20"></a>
  <a href="#soutenir"><img alt="Sponsor" src="https://img.shields.io/badge/Sponsor-Buy%20Me%20a%20Coffee%20%7C%20Afdian-6366f1?style=flat&labelColor=18181b&logo=githubsponsors&logoColor=white"></a>
  <a href="https://ironbee.ai/?utm_source=github&amp;utm_medium=badge&amp;utm_campaign=opensource&amp;utm_content=zheznanohana/nekodrop" target="_blank" rel="noopener noreferrer"><img alt="Sponsored by IronBee" src="https://console.ironbee.ai/badges/sponsored-by-ironbee.svg" height="20"></a>
</p>

<p align="center">
  <a href="https://trendshift.io/repositories/374013?utm_source=trendshift-badge&amp;utm_medium=badge&amp;utm_campaign=badge-trendshift-374013" target="_blank" rel="noopener noreferrer">
    <picture>
      <source media="(prefers-color-scheme: dark)" srcset="https://trendshift.io/api/badge/trendshift/repositories/374013/weekly?language=C%23&amp;theme=dark"/>
      <img src="https://trendshift.io/api/badge/trendshift/repositories/374013/weekly?language=C%23" alt="zheznanohana%2Fnekodrop | Trendshift Weekly" width="250" height="55"/>
    </picture>
  </a>
  <a href="https://trendshift.io/repositories/374013?utm_source=trendshift-badge&amp;utm_medium=badge&amp;utm_campaign=badge-trendshift-374013" target="_blank" rel="noopener noreferrer">
    <picture>
      <source media="(prefers-color-scheme: dark)" srcset="https://trendshift.io/api/badge/trendshift/repositories/374013/daily?language=C%23&amp;theme=dark"/>
      <img src="https://trendshift.io/api/badge/trendshift/repositories/374013/daily?language=C%23" alt="zheznanohana%2Fnekodrop | Trendshift" width="250" height="55"/>
    </picture>
  </a>
  <a href="https://upstar.dev/r/zheznanohana/nekodrop" target="_blank" rel="noopener noreferrer">
    <picture>
      <source media="(prefers-color-scheme: dark)" srcset="https://upstar.dev/badge/zheznanohana/nekodrop/day/windows-dark.svg"/>
      <img alt="Upstar: #1 Riser Of The Day in Windows, November 30, 2026" src="https://upstar.dev/badge/zheznanohana/nekodrop/day/windows.svg" width="250" height="55"/>
    </picture>
  </a>
</p>

> [!CAUTION]
> **Alerte Virus / Malware** : Les **SEULES** sources officielles de téléchargement de NekoDrop sont [GitHub Releases](https://github.com/zheznanohana/nekodrop/releases) et le site officiel **[nekodrop.studiozhe.com](https://nekodrop.studiozhe.com/)** ; il n'existe **AUCUN autre site officiel ni miroir tiers**. **`neko-drop.com` est un faux site malveillant distribuant des virus/chevaux de Troie** (son fichier `NekoDrop.v0.1.1.zip` de 67 Mo incite à contourner SmartScreen et à accorder les droits administrateur) — **NE téléchargez et N'exécutez RIEN depuis ce site !**
>
> **Attention aux commandes malveillantes dans les Issues** : Des attaquants publient régulièrement des commandes/scripts piégés dans les Issues en se faisant passer pour des correctifs. Même si une GitHub Action les supprime automatiquement, restez vigilants — **n'exécutez jamais de commandes ou de liens inconnus postés dans les Issues !**

<p align="center">
  <img src="../demo.gif" width="760" alt="Démo sur matériel réel : iPhone et Windows 11 échangeant via AirDrop natif avec un Intel AX201 intégré tout en gardant le Wi-Fi actif">
  <br>
  <sub>Matériel réel : iPhone d'origine (sans app) ↔ Windows 11 avec Intel AX201 intégré, Wi-Fi connecté en continu.</sub>
</p>

## Une application, six protocoles de partage

| Écosystème / Protocole | Appareils pairs | Sans app sur le pair ? | Notes |
|---|---|---|---|
| **Apple AirDrop** (AWDL natif) | iPhone · iPad · Mac | ✅ Natif | Apparaît directement dans la feuille AirDrop d'Apple ; jusqu'à **74,6 Mo/s** ; prend en charge **Contacts uniquement** (connexion Apple ID ou import de certificat Mac) et iOS / iPadOS 26.x |
| **OPPO Share** (expérimental) | OPPO · OnePlus · realme | ✅ Natif | Découverte radar BLE et transferts LAN rapides bidirectionnels sur le même Wi-Fi, plus scanner BLE de diagnostic anonymisé (opt-in) |
| **Xiaomi Share** (HyperOS / MIUI, expérimental) | Xiaomi, Redmi, HyperOS / MIUI | ✅ Intégré | Connectez-vous une seule fois par QR à un compte Xiaomi dans NekoDrop ou choisissez **Tout le monde (sans connexion)** dans le mode Xiaomi Share. Lyra / mDNS natif permet ensuite l’envoi et la réception entre PC et téléphone sur le même LAN, sans QR par transfert, ADB ni Xiaomi PC Manager. Testé sur matériel : PC → téléphone avec Xiaomi 12S Ultra et 17 Pro Max ; téléphone → PC avec Xiaomi 12S Ultra et 17 Pro Max. La réception par QR reste disponible pour les appareils anciens |
| **Google Quick Share** (expérimental) | Pixel · Samsung · autres Android avec Quick Share intégré | ✅ Natif | Bidirectionnel sur le même LAN ; vérifiez le code sur les deux appareils avant d'accepter. Réglez la visibilité sur Tout le monde ; pas de Wi-Fi Direct ni mode contacts pour l'instant (opt-in ; signalez votre modèle dans [#128](../../../../issues/128)) |
| **Huawei Share** (expérimental) | Téléphones et tablettes Huawei · HarmonyOS | ✅ Natif | Bidirectionnel sur le même LAN ; réglez le téléphone sur Tout le monde pour le premier transfert. Basé sur l'implémentation Huawei Share d'[anDrop](https://github.com/TakeruF/androp) (GPL-3.0) ; non encore testé sur Windows avec un appareil Huawei (opt-in) |
| **LocalSend** (v2, expérimental) | Android · iOS · macOS · Windows · Linux | App LocalSend requise | Solution de secours LAN universelle avec certificats TLS mutuels, partageant le même radar et la même interface qu'AirDrop (opt-in) |
| **Relais inter-écosystèmes par règles** (avec diagramme) | Toute paire AirDrop ⇄ OPPO Share ⇄ LocalSend | — | Transforme votre PC Windows en passerelle locale sans configuration : règles unidirectionnelles ou bidirectionnelles par appareil ; seules les sources correspondantes sont acceptées et relayées automatiquement (Quick Share et Huawei Share pas encore inclus) |

## Tout nouveau frontend natif Rust + GPUI (v3.4.0 stable)

À partir de `v3.3.0`, nekodrop **abandonne l'ancien client C# WPF et le runtime .NET** au profit d'un frontend entièrement réécrit en **Rust + GPUI** :

- **UI native accélérée GPU — zéro .NET, zéro WebView2 :** aucun moteur de navigateur embarqué ni surcharge .NET. L'interface, les moteurs de protocole et le service système sont 100 % Rust : démarrage plus rapide et empreinte mémoire réduite.
- **Installateur 75 % plus léger (~78 Mo → 19 Mo) :** les protocoles et le service partagent désormais un binaire unique `nekodrop-engine.exe`. Les firmwares Wi-Fi ne sont plus tous embarqués : l'installateur télécharge uniquement celui de votre carte avec vérification SHA-256.
- **Matériaux Windows Fluent & panneau latéral unifié :** support natif de **Mica / Mica Alt / Acrylic** (respectant la transparence système et le contraste élevé), bascule instantanée Système / Sombre / Clair, réglage en direct du rayon des cartes et thèmes personnalisés. Accueil et Paramètres partagent une fenêtre extensible fluide avec vues Radar / Liste / Grille et mode « Finder ».
- **Notifications Windows enrichies :** aperçus intégrés pour les photos, miniatures vidéo, titres et couvertures pour les liens Bilibili (`b23.tv`) et YouTube, avec actions directes (accepter, refuser, ouvrir, copier).

> La version stable actuelle est **v3.4.0**. Installez-la par-dessus la précédente pour conserver vos réglages, comptes, historiques et extensions. L’ancien client WPF reste disponible ici : [v3.2.0](https://github.com/zheznanohana/nekodrop/releases/tag/v3.2.0).

## Points forts

- **Jusqu'à 74,6 Mo/s en direct :** le moteur AirDrop natif Rust v3 transfère un fichier de 846 Mo à **74,6 Mo/s** (~30 % plus rapide). Mesures vérifiées : **53 Mo/s** bidirectionnel sur Intel AX201 (0 perte), **~48 Mo/s** sur MediaTek MT7922, et **25,8 Mo/s** en réception simultanée inter-canal / **~32 Mo/s** en émission A-MPDU sur Intel BE200 Wi-Fi 7 ([benchmarks](#vitesse)).
- **Rester en ligne + 100 % mode utilisateur :** mode **simultané** sur Intel et MediaTek (MT7902 / MT7925 / MT7922 / MT7920) en conservant votre adresse MAC d'origine. Basé sur un proxy de registres UMDF et 5 backends radio C / C++ en mode utilisateur : **aucune désactivation du Secure Boot ni mode Test Signing**, restauration Windows Wi-Fi en un clic.
- **Intégration Windows native :** menu contextuel premier niveau Windows 11 (**Envoyer avec nekodrop**), fenêtre flottante en bord d'écran (glisser-déposer fichiers, URL ou images web vers un ou plusieurs appareils), collage `Ctrl+V` (fichiers / captures / texte), feuille de partage Windows et tri automatique par type de fichier.
- **Boutique de plugins modulaire + bac à sable AppContainer :** chaque protocole hors AirDrop est activable à la demande. Prend en charge la [boutique officielle](https://github.com/zheznanohana/nekodrop-store) (index signé ECDSA P-256) et les extensions `ui-bar` / `ui-menu` ; les plugins tiers tournent dans un **bac à sable Windows AppContainer**. Interface en **9 langues** à bascule instantanée.
- **Options avancées et tranquillité :** Wi-Fi 6 (HE) et accélération du plan de données en option sur Intel (156–200 Mbit/s mesurés), mise à jour automatique Stable / Preview (miroirs GitHub + SHA-256) et watchdog de service.

## Architecture actuelle

`v3.3+` unifie toute la pile : **client Rust + GPUI → moteur et service Rust unifiés → radios C / C++ en mode utilisateur** :

| Couche | Composant | Rôle |
|---|---|---|
| **Frontend desktop** | `nekodrop.exe` (Rust + GPUI) | Rendu GPU, matériaux Fluent, vues Radar / Liste / Grille / Finder, icône système et notifications enrichies |
| **Moteur & service unifiés** | `nekodrop-engine.exe` (Rust) | Binaire unique lançant AirDrop, OPPO / Xiaomi Share, Quick Share, LocalSend et `NekoDropService` à la demande |
| **Processus isolés** | `nekodrop-huaweishare.exe` · `nekodrop-plugin-host.exe` | Huawei Share compilé séparément (GPL-3.0) ; plugins tiers isolés dans un AppContainer Windows |
| **Couche radio utilisateur** | 5 backends C / C++ + proxy UMDF / WinUSB | Intel / MediaTek / Realtek (Wi-Fi 7 et USB inclus) ; firmware téléchargé par carte à l'installation |

<sub>Note : l'ancien client C# WPF dans `app/` est conservé uniquement pour `v3.2.x` et versions antérieures.</sub>

[![nekodrop · Architecture actuelle · Rust / C++](../architecture.svg)](../ARCHITECTURE.md)

[Architecture](../ARCHITECTURE.md) · [Fonctionnement](../HOW-IT-WORKS.md)

## Vitesse

**Moteur AirDrop natif Rust v3** (`v3.0.0+`) : même fichier de 846 Mo vers le même iPhone — 57,3 Mo/s sur l'ancien moteur contre **74,6 Mo/s** sur v3 (~30 % plus rapide ; autre essai : 68,8 Mo/s).

| Carte / Scénario | Débit mesuré | Notes |
|---|---|---|
| **Intel AX201** (HE80 + MTU 1500) | Envoi **53,00 Mo/s** · Réception **53,28 Mo/s** | 846 Mo en ~16 s, 99,85 % Block Ack, 0 perte |
| **Intel AX211** (après correctif A-MPDU) | Envoi **20–58 Mo/s** | Tests communauté (contre 0,3–4 Mo/s avant, [#133](../../../../pull/133)) |
| **MediaTek MT7922 / RZ616** | **~48 Mo/s** | INFRA_AP HE80 + 256-token TX_FREE + A-MSDU ([#387](../../../../pull/387)) |
| **Realtek RTL8852BE** (à la demande) | **32–40 Mo/s** bidirectionnel | Vérifié sur un PC ([#350](../../../../pull/350)) |
| **Intel BE200** (Wi-Fi 7) | Envoi **~32 Mo/s** · Réception simultanée **25,8 Mo/s** | Wi-Fi maintenu en continu ([#439](../../../../pull/439), [#528](../../../../pull/528)) |
| **Realtek RTL8922AE** (Wi-Fi 7, à la demande) | **22–33 Mo/s** | Avec Block Ack ([#256](../../../../pull/256)) |
| **Intel BE211** (Wi-Fi 7, Panther Lake) | Envoi pic **24,6 Mo/s** · Réception **23,8 Mo/s** | 18+ Mo/s soutenus ([#477](../../../../pull/477)) |
| **Realtek RTL8852CE** / **MT7902** | **~24,5 Mo/s** / **~15 Mo/s** | RTL8852CE à la demande ; MT7902 RX A-MPDU bidirectionnel |
| **Téléchargement Wi-Fi simultané Intel** | **156–200 Mbit/s** | Avec accélération du plan de données (RX BA 64 slots + double TAP) |

Méthode de mesure : [docs/TESTING.md](../TESTING.md).

## Cartes Wi-Fi prises en charge

Utilise la carte Wi-Fi PCIe / CNVi intégrée de votre PC portable ou fixe — aucun adaptateur USB requis. Les cartes sont classées en cinq niveaux selon les tests sur matériel réel :

| Niveau | Critères |
|---|---|
| <img src="../badges/tier-diamond.png" alt="Diamond" height="24"> | Wi-Fi simultané + AirDrop bidirectionnel stable avec débit mesuré **≥ 20 Mo/s dans les deux sens** (avec mesures) |
| <img src="../badges/tier-platinum.png" alt="Platinum" height="24"> | Wi-Fi simultané + AirDrop bidirectionnel stable et restitution propre du Wi-Fi à Windows |
| <img src="../badges/tier-gold.png" alt="Gold" height="24"> | AirDrop bidirectionnel stable en mode À la demande et restitution propre du Wi-Fi à Windows |
| <img src="../badges/tier-silver.png" alt="Silver" height="24"> | AirDrop bidirectionnel vérifié sur matériel réel, avec restrictions connues ou test initial sur une seule machine |
| <img src="../badges/tier-bronze.png" alt="Bronze" height="24"> | Pilote compilé ou firmware / DMA vérifié, mais AirDrop de bout en bout avec Apple pas encore testé |
| <img src="../badges/tier-unsupported.png" alt="Unsupported" height="24"> | Aucun firmware amont ni voie ouverte en mode utilisateur |

<!-- cards:begin -->
| Fabricant | Backend | Cartes | Modes | Niveau |
|---|---|---|---|---|
| **Intel** | `iwxradio` | AX201 · Qu/QuZ<br><sub>8086:02F0 8086:06F0 8086:34F0 8086:3DF0 8086:4DF0 8086:43F0 8086:A0F0</sub> | Simultané / À la demande | <img src="../badges/tier-diamond.png" alt="Diamond" height="24"> |
| **Intel** | `iwxradio` | AX200<br><sub>8086:2723</sub> | Simultané / À la demande | <img src="../badges/tier-diamond.png" alt="Diamond" height="24"><br><sub>TX / RX: 37.82 / 38.99 MB/s [#1](https://github.com/zheznanohana/nekodrop/issues/1) [#4](https://github.com/zheznanohana/nekodrop/issues/4)</sub> |
| **Intel** | `iwxradio` | AX210<br><sub>8086:2725</sub> | Simultané / À la demande | <img src="../badges/tier-platinum.png" alt="Platinum" height="24"><br><sub>[#14](https://github.com/zheznanohana/nekodrop/issues/14) [#18](https://github.com/zheznanohana/nekodrop/issues/18)</sub> |
| **Intel** | `iwxradio` | AX211 · So<br><sub>8086:7AF0 8086:7A70 8086:51F0 8086:51F1 8086:54F0 8086:7F70</sub> | Simultané / À la demande | <img src="../badges/tier-diamond.png" alt="Diamond" height="24"><br><sub>[#9](https://github.com/zheznanohana/nekodrop/issues/9) [#133](https://github.com/zheznanohana/nekodrop/issues/133)</sub> |
| **Intel** | `iwxradio` | AX411 / Killer AX1690 · So<br><sub>8086:7AF0 8086:7A70 8086:51F0 8086:51F1 8086:54F0 8086:7F70</sub> | Simultané / À la demande | <img src="../badges/tier-platinum.png" alt="Platinum" height="24"><br><sub>[#7](https://github.com/zheznanohana/nekodrop/issues/7)</sub> |
| **Intel** | `iwxradio` | AX203 / AX211 · Arrow Lake<br><sub>8086:7740</sub> | Simultané / À la demande | <img src="../badges/tier-platinum.png" alt="Platinum" height="24"><br><sub>[#30](https://github.com/zheznanohana/nekodrop/issues/30)</sub> |
| **Intel** | `iwxradio` | AC 9560 / 9462 · Qu/QuZ<br><sub>8086:02F0 8086:06F0 8086:34F0 8086:3DF0 8086:4DF0 8086:43F0 8086:A0F0</sub> | Simultané / À la demande | <img src="../badges/tier-platinum.png" alt="Platinum" height="24"> |
| **Intel** | `iwxradio` | AX201 · SoF/HR2<br><sub>8086:7AF0 8086:7A70 · 00748086</sub> | Simultané / À la demande | <img src="../badges/tier-silver.png" alt="Silver" height="24"><br><sub>TX / RX: 54.86 / — MB/s</sub> |
| **Intel** | `iwxradio` | AX211 · Ma<br><sub>8086:7E40</sub> | Simultané / À la demande | <img src="../badges/tier-silver.png" alt="Silver" height="24"><br><sub>[#246](https://github.com/zheznanohana/nekodrop/issues/246) [#549](https://github.com/zheznanohana/nekodrop/issues/549) [#551](https://github.com/zheznanohana/nekodrop/issues/551) [#552](https://github.com/zheznanohana/nekodrop/issues/552)</sub> |
| **Intel** | `iwxradio` | AX211 · Bz / GF<br><sub>8086:A840 · 00908086 00948086 00988086 009C8086</sub> | Simultané / À la demande | <img src="../badges/tier-bronze.png" alt="Bronze" height="24"><br><sub>[#383](https://github.com/zheznanohana/nekodrop/issues/383)</sub> |
| **Intel** | `iwxradio` | AX211 · Panther Lake GF<br><sub>8086:E440 · 00948086</sub> | Simultané / À la demande | <img src="../badges/tier-silver.png" alt="Silver" height="24"><br><sub>[#428](https://github.com/zheznanohana/nekodrop/issues/428)</sub> |
| **Intel** | `iwxradio` | BE200<br><sub>8086:272B</sub> | Simultané / À la demande 🧪 | <img src="../badges/tier-silver.png" alt="Silver" height="24"><br><sub>[#438](https://github.com/zheznanohana/nekodrop/issues/438) [#439](https://github.com/zheznanohana/nekodrop/issues/439) [#528](https://github.com/zheznanohana/nekodrop/issues/528) [#617](https://github.com/zheznanohana/nekodrop/issues/617)</sub> |
| **Intel** | `iwxradio` | BE201 · FM<br><sub>8086:A840 8086:7740</sub> | Simultané / À la demande 🧪 | <img src="../badges/tier-silver.png" alt="Silver" height="24"><br><sub>[#540](https://github.com/zheznanohana/nekodrop/issues/540) [#656](https://github.com/zheznanohana/nekodrop/issues/656)</sub> |
| **Intel** | `iwxradio` | BE211 · Panther Lake WH<br><sub>8086:E440</sub> | Simultané / À la demande 🧪 | <img src="../badges/tier-silver.png" alt="Silver" height="24"><br><sub>TX / RX: 14.85 / 6.02 MB/s [#477](https://github.com/zheznanohana/nekodrop/issues/477) [#558](https://github.com/zheznanohana/nekodrop/issues/558) [#572](https://github.com/zheznanohana/nekodrop/issues/572)</sub> |
| **MediaTek** | `mtkradio` | MT7922 / AMD RZ616<br><sub>14C3:7922 14C3:0616 0B48:7922</sub> | Simultané / À la demande (5 GHz) | <img src="../badges/tier-diamond.png" alt="Diamond" height="24"><br><sub>[#387](https://github.com/zheznanohana/nekodrop/issues/387) [#529](https://github.com/zheznanohana/nekodrop/issues/529) [#620](https://github.com/zheznanohana/nekodrop/issues/620)</sub> |
| **MediaTek** | `mtradio` | MT7925 / AMD RZ717<br><sub>14C3:7925 14C3:0717</sub> | Simultané / À la demande (5 GHz) | <img src="../badges/tier-diamond.png" alt="Diamond" height="24"><br><sub>TX / RX: 40.25 / 14.85 MB/s [#547](https://github.com/zheznanohana/nekodrop/issues/547)</sub> |
| **MediaTek** | `mtradio` | MT7902<br><sub>14C3:7902</sub> | Simultané / À la demande (5 GHz) | <img src="../badges/tier-platinum.png" alt="Platinum" height="24"><br><sub>[#34](https://github.com/zheznanohana/nekodrop/issues/34) [#47](https://github.com/zheznanohana/nekodrop/issues/47)</sub> |
| **MediaTek** | `mtkradio` | MT7920<br><sub>14C3:7920</sub> | Simultané / À la demande (5 GHz) | <img src="../badges/tier-platinum.png" alt="Platinum" height="24"><br><sub>[#490](https://github.com/zheznanohana/nekodrop/issues/490) [#505](https://github.com/zheznanohana/nekodrop/issues/505)</sub> |
| **MediaTek** | `mtkradio` | MT7921 / AMD RZ608<br><sub>14C3:7961 14C3:0608</sub> | À la demande | <img src="../badges/tier-silver.png" alt="Silver" height="24"><br><sub>[#623](https://github.com/zheznanohana/nekodrop/issues/623) [#643](https://github.com/zheznanohana/nekodrop/issues/643) [#644](https://github.com/zheznanohana/nekodrop/issues/644)</sub> |
| **MediaTek** | `mtradio` | MT7927 / AMD RZ738<br><sub>14C3:7927 14C3:6639 14C3:0738</sub> | À la demande | <img src="../badges/tier-silver.png" alt="Silver" height="24"> |
| **Realtek** | `devourer` | RTL8852CE<br><sub>10EC:C852</sub> | À la demande | <img src="../badges/tier-gold.png" alt="Gold" height="24"> |
| **Realtek** | `rtw89radio` | RTL8922AE<br><sub>10EC:8922</sub> | À la demande | <img src="../badges/tier-gold.png" alt="Gold" height="24"><br><sub>[#256](https://github.com/zheznanohana/nekodrop/issues/256)</sub> |
| **Realtek** | `rtw89radio` | RTL8922AE-VS<br><sub>10EC:892B</sub> | À la demande | <img src="../badges/tier-bronze.png" alt="Bronze" height="24"><br><sub>[#533](https://github.com/zheznanohana/nekodrop/issues/533) [#534](https://github.com/zheznanohana/nekodrop/issues/534)</sub> |
| **Realtek** | `devourer` | RTL8852BE<br><sub>10EC:B852</sub> | À la demande | <img src="../badges/tier-silver.png" alt="Silver" height="24"> |
| **Realtek** | `devourer` | RTL8852BE · B85B<br><sub>10EC:B85B</sub> | À la demande | <img src="../badges/tier-bronze.png" alt="Bronze" height="24"> |
| **Realtek** | `devourer` | RTL8822CE<br><sub>10EC:C822</sub> | À la demande | <img src="../badges/tier-silver.png" alt="Silver" height="24"> |
| **Realtek** | `devourer` | RTL8821CE<br><sub>10EC:C821</sub> | À la demande | <img src="../badges/tier-silver.png" alt="Silver" height="24"><br><sub>[#565](https://github.com/zheznanohana/nekodrop/issues/565)</sub> |
| **Realtek** | `devourer` | RTL8832CU / RTL8852CU · USB<br><sub>2357:0150</sub> | À la demande · USB | <img src="../badges/tier-gold.png" alt="Gold" height="24"><br><sub>[#531](https://github.com/zheznanohana/nekodrop/issues/531)</sub> |
| **Realtek** | `devourer` | RTL8821CU · USB<br><sub>0BDA:C820 · MI_02</sub> | À la demande · USB | <img src="../badges/tier-silver.png" alt="Silver" height="24"><br><sub>[#525](https://github.com/zheznanohana/nekodrop/issues/525) [#599](https://github.com/zheznanohana/nekodrop/issues/599)</sub> |
| **Realtek** | `devourer` | RTL8811CU · USB<br><sub>0BDA:C811</sub> | À la demande · USB | <img src="../badges/tier-silver.png" alt="Silver" height="24"><br><sub>[#614](https://github.com/zheznanohana/nekodrop/issues/614)</sub> |
| **Intel** | `iwmradio` | AC 9560 · Jefferson Peak<br><sub>8086:A370</sub> | À la demande | <img src="../badges/tier-silver.png" alt="Silver" height="24"><br><sub>[#653](https://github.com/zheznanohana/nekodrop/issues/653) [#659](https://github.com/zheznanohana/nekodrop/issues/659)</sub> |

**[Compatibilité et tests ↗](https://nekodrop.studiozhe.com/cards/?lang=fr)** · Compatibles / En cours / Non pris en charge · 2026-12-22
<!-- cards:end -->

> **Promotion et rétrogradation :** Toute carte progresse (Bronze → Silver → Gold → Platinum → Diamond) dès que des rapports de diagnostic et mesures réelles répondent aux critères ; les cartes présentant des régressions graves non maintenues peuvent être rétrogradées.
> Les cartes non listées ne sont pas prises en charge pour AWDL. Liste complète des PCI ID et guide de portage : **[Compatibilité cartes](../COMPATIBILITY.md)** · **[Statut et portage](../CARDS.md)**.

## Adapter votre carte Wi-Fi

Si votre carte ne figure pas dans la liste, utilisez le [**skill `add-wifi-card`**](../../.agents/skills/add-wifi-card/SKILL.md) inclus dans le dépôt ou confiez la tâche à l'[**agent open-source `wifi-card-adapter`**](../../.claude/agents/wifi-card-adapter.md).

- Le **skill** fournit la méthode étape par étape : identifier la puce, vérifier si un backend existant convient, compiler puis tester AirDrop bidirectionnel et la restitution Wi-Fi (démarrage → [débit Block Ack / A-MPDU](../../.agents/skills/add-wifi-card/references/throughput.md) → mode simultané → fiabilité veille/scan/restitution, avec [flux de test à distance](../../.agents/skills/add-wifi-card/references/field-testing.md)).
- L'**agent** exécute ce skill de bout en bout : lit l'ID matériel ou l'issue, évalue avant de modifier, lance les vérifications hors ligne et résume les changements avec un plan de test. Il n'installe jamais de pilote ni ne démarre la radio sans votre confirmation explicite.

1. Clonez le dépôt et ouvrez sa racine dans votre assistant de code (le skill est déjà inclus).

   ```powershell
   git clone https://github.com/zheznanohana/nekodrop.git
   cd nekodrop
   ```

2. Copiez le premier ID matériel complet dans **Gestionnaire de périphériques → Cartes réseau → Propriétés → Détails → Numéros d'identification du matériel** et notez votre version Windows (ou générez un [rapport de diagnostic](../SUPPORT.md#reporting-a-problem-the-diagnostic-report)).
3. Dans Claude Code, demandez « use wifi-card-adapter to adapt my card » ou lancez `/add-wifi-card` ; dans Codex, lancez `$add-wifi-card`. Pour d'autres assistants, pointez vers [`.agents/skills/add-wifi-card/SKILL.md`](../../.agents/skills/add-wifi-card/SKILL.md).
4. Vous préférez ne pas le faire vous-même ? Ouvrez une issue [**New Wi-Fi card**](../../../../issues/new?template=new_card.yml) avec l'ID matériel et un rapport de diagnostic.

> Use `add-wifi-card` to assess and adapt my Wi-Fi card. Its hardware ID is `<full hardware ID>` and my Windows version and build are `<version and build>`. First check whether an existing backend applies, with two-way AirDrop in On-Demand mode as the initial goal.

La prise en charge dépend des tests réels sur Windows. Si vous envisagez d'acheter une carte pour l'adapter pour la communauté, consultez le **[Programme d'aide matérielle et registre transparent](../SPONSOR.md)**.

## Installation et restauration

> [!WARNING]
> **Avertissement :** L'installation et l'utilisation de nekodrop remplacent ou prennent le contrôle du pilote de votre carte Wi-Fi et de composants réseau du système, ce qui comporte un risque de dysfonctionnement Wi-Fi, de conflit de pilotes ou d'autres problèmes système. **Il est vivement recommandé de créer un point de restauration Windows avant d'installer ou de mettre à jour** (menu Démarrer → « Créer un point de restauration » → activer la protection sur le lecteur système → « Créer ») et de sauvegarder vos données importantes. Ce logiciel est fourni « tel quel », sans garantie d'aucune sorte ; vous l'utilisez à vos propres risques.

1. Prérequis : **Windows 10 2004+ / Windows 11 x64**, une carte Wi-Fi prise en charge, Bluetooth activé.
2. Téléchargez `nekodrop-<version>-setup.exe` depuis **[Releases](../../../../releases/latest)** ou le site officiel **[nekodrop.studiozhe.com](https://nekodrop.studiozhe.com/)** et lancez-le. *(L'installateur `v3.3+` pèse seulement **~19 Mo** et télécharge uniquement le firmware Wi-Fi de votre carte avec contrôle SHA-256 à la première installation. Signé via SignPath — certificat de test actuellement, voir [Politique de signature](../CODE-SIGNING.md) ; si SmartScreen s'affiche, cliquez sur **Informations complémentaires → Exécuter quand même**. Voir [Confidentialité](../PRIVACY.md).)*
3. Cliquez sur le chat violet dans la zone de notification et activez **Autoriser la réception**. Sur votre iPhone, réglez AirDrop sur **Tout le monde pendant 10 minutes** (ou connectez votre Apple ID pour **Contacts uniquement**).
4. Pour activer **OPPO Share**, **Xiaomi Share**, **Quick Share**, **Huawei Share**, **LocalSend** ou les **règles de relais**, ouvrez **Paramètres → Partage et relais**. (À partir de la preview 2.7.4, une nouvelle installation n'inclut qu'AirDrop : activez d'abord le module dans **Paramètres → Plugins** ; les mises à jour conservent vos modules.)

**Un problème ?** Menu Démarrer → **nekodrop - restore Windows Wi-Fi** rend immédiatement votre carte Wi-Fi à Windows. Plus d'infos : [Dépannage](../SUPPORT.md).

## Captures d'écran

<table>
  <tr>
    <td align="center"><img src="../screenshots/gpui-home-en.png" width="295" alt="Nouveau panneau principal Rust + GPUI : radar, glisser-déposer et historique"><br><sub>Nouvel accueil GPUI : fond Fluent, radar et glisser-déposer</sub></td>
    <td align="center"><img src="../screenshots/gpui-settings-en.jpg" width="460" alt="Nouvelle fenêtre de paramètres unifiée Rust + GPUI"><br><sub>Barre latérale unifiée : fond Mica, couleurs d'accent et rayon en direct</sub></td>
  </tr>
</table>

Plus de captures et toutes les fonctionnalités : [Guide d'utilisation](../USAGE.md).

## Documentation

| Document | Contenu |
|---|---|
| [Guide d'utilisation](../USAGE.md) | Fonctionnalités, installation, modes, sécurité Wi-Fi, Contacts uniquement, Android / LocalSend / Relais, mises à jour, désinstallation |
| [Dépannage](../SUPPORT.md) | Problèmes courants, restauration en un clic, génération d'un rapport de diagnostic anonymisé |
| [Compatibilité cartes](../COMPATIBILITY.md) · [Statut](../CARDS.md) | PCI IDs complets, firmwares, notes par carte et guide de portage |
| [Types de fichiers pris en charge](../FILE-TYPES.md) | Règles et limites d'envoi de fichiers/dossiers |
| [Architecture](../ARCHITECTURE.md) · [Comment ça marche](../HOW-IT-WORKS.md) | Architecture actuelle en Rust, fonctionnement interne, compilation depuis les sources |
| [Crédits](../CREDITS.md) | Contributeurs, sources open-source amont, licences |
| [Programme d'aide matérielle et registre](../SPONSOR.md) | Règles de subvention Wi-Fi, procédure de demande et registre public des recettes/dépenses |
| [Guide de création de modules](../MODULE-GUIDE.md) · [Référence modules](../PLUGINS.md) | Créer un module, permissions et paramètres, publier dans la boutique |
| [Confidentialité](../PRIVACY.md) | Adresses contactées et données envoyées par nekodrop |
| [Journal des modifications](../../CHANGELOG.md) | Historique complet des versions Stable et Preview |

## Communauté

Rejoignez le groupe QQ des utilisateurs nekodrop pour échanger et partager vos journaux matériels : **1137780084**

<p>
  <img src="../community/qq-group.jpg" width="240" alt="QR code du groupe QQ nekodrop, numéro 1137780084">
</p>

Lien communautaire : [LINUX DO](https://linux.do/).

## Contributeurs

[@ZyphrZero](https://github.com/ZyphrZero) a testé AirDrop bidirectionnel, les largeurs de canal et les modes Wi-Fi sur la [variante AX201 SoF/HR2](../AX201-SOF.md).

Merci à [@BaiBaiAi](https://github.com/BaiBaiAi), [@XXD051030](https://github.com/XXD051030), [@GGBond-cer](https://github.com/GGBond-cer), [@DaiJiequn](https://github.com/DaiJiequn), [@sh17632](https://github.com/sh17632), [@YiHoooong](https://github.com/YiHoooong), [@Yanlyn](https://github.com/Yanlyn), [@lincoo2019](https://github.com/lincoo2019), [@CarzyBilly](https://github.com/CarzyBilly), [@Aobing-code](https://github.com/Aobing-code), [@Futaoj](https://github.com/Futaoj), [@Benson5650](https://github.com/Benson5650), [@FaithAluten](https://github.com/FaithAluten), [@CaoLiang114](https://github.com/CaoLiang114), [@LiGonghao3](https://github.com/LiGonghao3), [@Zhanyuanium](https://github.com/Zhanyuanium), [@fysdm](https://github.com/fysdm), [@xiaohei2333](https://github.com/xiaohei2333), [@dddd-zdf](https://github.com/dddd-zdf), [@xiaoyueRX](https://github.com/xiaoyueRX), [@GUOLTAI](https://github.com/GUOLTAI), [@leod86](https://github.com/leod86), [@jebhi](https://github.com/jebhi), [@imReker](https://github.com/imReker), [@mitang-tal](https://github.com/mitang-tal), [@Kaleidoscope-C](https://github.com/Kaleidoscope-C), [@Valtarean](https://github.com/Valtarean), [@projecthorizon993](https://github.com/projecthorizon993), [@luna-kaze](https://github.com/luna-kaze), [@charleszhang309](https://github.com/charleszhang309), [@RayrenSX](https://github.com/RayrenSX), [@konik-yt](https://github.com/konik-yt), [@mihomoQ](https://github.com/mihomoQ), [@eitelkeit0708](https://github.com/eitelkeit0708), [@cute-aaa](https://github.com/cute-aaa), [@TakeruF](https://github.com/TakeruF), [@Anira-Dev](https://github.com/Anira-Dev), [@zero1025](https://github.com/zero1025), [@Windyskr](https://github.com/Windyskr), [@Shigz007](https://github.com/Shigz007), [@puppywang](https://github.com/puppywang), [@yiming564](https://github.com/yiming564), [@Ptnan7](https://github.com/Ptnan7), [@pedestrian139](https://github.com/pedestrian139), [@nyako-cake](https://github.com/nyako-cake), [@J1mmyLau](https://github.com/J1mmyLau), ainsi qu'à tous ceux qui ont envoyé des logs et retours matériels. Voir [Crédits](../CREDITS.md#contributors).

Les traductions de l'interface (chinois traditionnel, japonais, coréen, français, espagnol, russe, ukrainien) sont gérées sur [Crowdin](https://crowdin.com/project/nekodrop). Les nouvelles chaînes sont d'abord pré-remplies par IA et marquées non approuvées ; les locuteurs natifs sont invités à les relire directement dans le navigateur.

Les rapports de bugs avec un [rapport de diagnostic](../SUPPORT.md#reporting-a-problem-the-diagnostic-report) sont les bienvenus dans [Issues](../../../../issues).

## Soutenir

Les dons servent en priorité à subventionner l'achat de cartes Wi-Fi pour les contributeurs communautaires qui adaptent et testent de nouveaux contrôleurs sur matériel réel. Règles et registre public disponibles dans le **[Programme d'aide matérielle et registre transparent](../SPONSOR.md)**.

<a href="https://buymeacoffee.com/nanohana"><img alt="Buy Me a Coffee" src="https://img.shields.io/badge/Buy%20Me%20a%20Coffee-nanohana-FFDD00?style=for-the-badge&logo=buymeacoffee&logoColor=black"></a>
<a href="https://afdian.com/a/nanohana"><img alt="Afdian" src="https://img.shields.io/badge/Afdian-nanohana-946ce6?style=for-the-badge"></a>

## Licence

**GPL-2.0** ([LICENSE](../../LICENSE)) ; les composants tiers intégrés conservent leurs propres licences ([détails](../CREDITS.md#license)).

### Avertissement et clause de non-responsabilité

- **Projet indépendant et marques déposées** : nekodrop est un projet open-source indépendant, sans affiliation ni approbation d'Apple, Microsoft, Google, Huawei, Xiaomi, OPPO, vivo, Honor, Intel, MediaTek, Realtek ou de tout autre fabricant. AirDrop, iPhone, iPad et Mac sont des marques d'Apple Inc. ; Windows est une marque de Microsoft Corporation ; Intel est une marque d'Intel Corporation ; Quick Share, Huawei Share, Xiaomi Share, LocalSend et autres noms appartiennent à leurs propriétaires respectifs et ne sont mentionnés qu'à titre descriptif de compatibilité.
- **Interopérabilité et conformité** : Ce projet repose exclusivement sur des pilotes open-source publics, des spécifications publiques et des recherches d'interopérabilité ; il ne contient aucun code ni document interne soumis à un accord de confidentialité (NDA). Les utilisateurs doivent respecter les réglementations locales en matière de radiofréquences et de cybersécurité.
- **Comptes optionnels, plugins et distribution** : Les fonctionnalités de connexion optionnelles (comme « Contacts uniquement ») sont activées volontairement par l'utilisateur en connexion locale directe ; ce projet ne collecte, ne stocke ni ne relaie aucun identifiant ou fichier. Les plugins tiers, thèmes et tout binaire distribué hors des [GitHub Releases](https://github.com/zheznanohana/nekodrop/releases) officielles ou du site officiel [nekodrop.studiozhe.com](https://nekodrop.studiozhe.com/) relèvent exclusivement de leurs éditeurs respectifs et sont sans lien avec ce projet.
- **Absence de garantie** : nekodrop prend temporairement le contrôle de votre carte Wi-Fi via un proxy en mode utilisateur. Logiciel expérimental fourni « tel quel » (AS IS) sous GPL-2.0, sans aucune garantie ; tout risque de coupure réseau, d'instabilité système ou de perte de données incombe à l'utilisateur.

## Historique des étoiles

<a href="https://star-history.com/#zheznanohana/nekodrop&Date">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://api.star-history.com/svg?repos=zheznanohana/nekodrop&type=Date&theme=dark" />
    <source media="(prefers-color-scheme: light)" srcset="https://api.star-history.com/svg?repos=zheznanohana/nekodrop&type=Date" />
    <img alt="Star History Chart" src="https://api.star-history.com/svg?repos=zheznanohana/nekodrop&type=Date" />
  </picture>
</a>
