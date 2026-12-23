# Supported cards

[简体中文](Supported-Cards) · English

nekodrop isn't an ordinary app: it drives the Wi-Fi chip directly, so **only cards that have been specifically ported work**. It is never "just add a device ID"; each chip family needs its own driver port.

## Finding out which card you have

- Open **Device Manager → Network adapters** and look for the entry with Wi-Fi or Wireless in its name.
- The installer checks for you: if there is no supported Wi-Fi card, it refuses to install and lists the cards it found and why.
- Without installing nekodrop, you can download [`installer/report.ps1`](https://github.com/zheznanohana/nekodrop/blob/main/installer/report.ps1) and run `powershell -ExecutionPolicy Bypass -File report.ps1`. It lists every Wi-Fi card's PCI / USB ID and whether nekodrop can run on it.

## Support list

For what "Concurrent" and "On demand" mean, see [Modes](Modes-Concurrent-vs-On-Demand-en). In short:

- **Concurrent**: one card does Wi-Fi internet and AirDrop at once. Windows' Wi-Fi icon disappears and your internet goes through nekodrop.
- **On demand**: Windows keeps Wi-Fi as usual; nekodrop borrows the card only while AirDrop is in use, and Wi-Fi drops while it does.

<!-- cards:begin -->
[Adapter status & evidence](https://nekodrop.studiozhe.com/cards/?lang=en) · 2026-12-22 · [Race](https://nekodrop.studiozhe.com/race/)

Built-in: Diamond = stable concurrent with 20+ MB/s both ways; Platinum = stable concurrent and restore; Gold = stable on demand and restore; Silver = two-way but limited; Bronze = awaiting two-way tests. Work in progress is not shipped.

TX / RX: best concurrent AirDrop race averages, not peaks. Unsupported examples are not exhaustive. RTL8821CU: use MI_02 only, disable internal MI_00 Bluetooth and use external BLE with the peripheral role.

| Adapter | Hardware ID | Mode | Tier / status | Evidence & pending tests |
|---|---|---|---|---|
| Intel AX201 · Qu/QuZ | 8086:02F0 8086:06F0 8086:34F0 8086:3DF0 8086:4DF0 8086:43F0 8086:A0F0 | Concurrent / On demand | Diamond | Common CNVi, not SoF/HR2.  |
| Intel AX200 | 8086:2723 | Concurrent / On demand | Diamond | Both concurrent race averages exceed 20 MB/s. TX / RX: 37.82 / 38.99 MB/s. [#1](https://github.com/zheznanohana/nekodrop/issues/1) [#4](https://github.com/zheznanohana/nekodrop/issues/4) |
| Intel AX210 | 8086:2725 | Concurrent / On demand | Platinum | The leaderboard groups AX210, AX211 and AX411. [#14](https://github.com/zheznanohana/nekodrop/issues/14) [#18](https://github.com/zheznanohana/nekodrop/issues/18) |
| Intel AX211 · So | 8086:7AF0 8086:7A70 8086:51F0 8086:51F1 8086:54F0 8086:7F70 | Concurrent / On demand | Diamond | Standard GF radio. Check subsystem and RF. [#9](https://github.com/zheznanohana/nekodrop/issues/9) [#133](https://github.com/zheznanohana/nekodrop/issues/133) |
| Intel AX411 / Killer AX1690 · So | 8086:7AF0 8086:7A70 8086:51F0 8086:51F1 8086:54F0 8086:7F70 | Concurrent / On demand | Platinum | GF4 radio. Family scores are not model scores. [#7](https://github.com/zheznanohana/nekodrop/issues/7) |
| Intel AX203 / AX211 · Arrow Lake | 8086:7740 | Concurrent / On demand | Platinum | HR / GF; see BE201 for FM boards. [#30](https://github.com/zheznanohana/nekodrop/issues/30) |
| Intel AC 9560 / 9462 · Qu/QuZ | 8086:02F0 8086:06F0 8086:34F0 8086:3DF0 8086:4DF0 8086:43F0 8086:A0F0 | Concurrent / On demand | Platinum | Supported CNVi platforms only, excluding A370 and 9DF0.  |
| Intel AX201 · SoF/HR2 | 8086:7AF0 8086:7A70 · 00748086 | Concurrent / On demand | Silver | 00748086 only. Width limits on 44 / 149; no race RX. TX / RX: 54.86 / — MB/s.  |
| Intel AX211 · Ma | 8086:7E40 | Concurrent / On demand | Silver | Retest cross-channel speeds. #551 and #552 pending. [#246](https://github.com/zheznanohana/nekodrop/issues/246) [#549](https://github.com/zheznanohana/nekodrop/issues/549) [#551](https://github.com/zheznanohana/nekodrop/issues/551) [#552](https://github.com/zheznanohana/nekodrop/issues/552) |
| Intel AX211 · Bz / GF | 8086:A840 · 00908086 00948086 00988086 009C8086 | Concurrent / On demand | Bronze | Built in. Needs two-way evidence for this variant. [#383](https://github.com/zheznanohana/nekodrop/issues/383) |
| Intel AX211 · Panther Lake GF | 8086:E440 · 00948086 | Concurrent / On demand | Silver | GF subsystem; two-way test on one PC. [#428](https://github.com/zheznanohana/nekodrop/issues/428) |
| Intel BE200 | 8086:272B | Concurrent / On demand 🧪 | Silver | Experimental concurrent mode; retest cross-channel startup and recovery. [#438](https://github.com/zheznanohana/nekodrop/issues/438) [#439](https://github.com/zheznanohana/nekodrop/issues/439) [#528](https://github.com/zheznanohana/nekodrop/issues/528) [#617](https://github.com/zheznanohana/nekodrop/issues/617) |
| Intel BE201 · FM | 8086:A840 8086:7740 | Concurrent / On demand 🧪 | Silver | Exclude AX211 on A840. On 7740: 00E0 / 00E4 / 00E8 / 00EC (8086) only. [#540](https://github.com/zheznanohana/nekodrop/issues/540) [#656](https://github.com/zheznanohana/nekodrop/issues/656) |
| Intel BE211 · Panther Lake WH | 8086:E440 | Concurrent / On demand 🧪 | Silver | Excludes 00948086. Retest long concurrent sessions. TX / RX: 14.85 / 6.02 MB/s. [#477](https://github.com/zheznanohana/nekodrop/issues/477) [#558](https://github.com/zheznanohana/nekodrop/issues/558) [#572](https://github.com/zheznanohana/nekodrop/issues/572) |
| MediaTek MT7922 / AMD RZ616 | 14C3:7922 14C3:0616 0B48:7922 | Concurrent / On demand (5 GHz) | Diamond | Some systems report hand-back issues. Keep the OEM driver available. [#387](https://github.com/zheznanohana/nekodrop/issues/387) [#529](https://github.com/zheznanohana/nekodrop/issues/529) [#620](https://github.com/zheznanohana/nekodrop/issues/620) |
| MediaTek MT7925 / AMD RZ717 | 14C3:7925 14C3:0717 | Concurrent / On demand (5 GHz) | Diamond | MT7925 race values; tier based on prior tests, #547 pending. TX / RX: 40.25 / 14.85 MB/s. [#547](https://github.com/zheznanohana/nekodrop/issues/547) |
| MediaTek MT7902 | 14C3:7902 | Concurrent / On demand (5 GHz) | Platinum | Concurrent mode requires 5 GHz. [#34](https://github.com/zheznanohana/nekodrop/issues/34) [#47](https://github.com/zheznanohana/nekodrop/issues/47) |
| MediaTek MT7920 | 14C3:7920 | Concurrent / On demand (5 GHz) | Platinum | Two Acer Nitro two-way tests; 5 GHz concurrency and driver hand-back verified. [#490](https://github.com/zheznanohana/nekodrop/issues/490) [#505](https://github.com/zheznanohana/nekodrop/issues/505) |
| MediaTek MT7921 / AMD RZ608 | 14C3:7961 14C3:0608 | On demand | Silver | 7961: 41 TX / 49 RX MB/s in #643. Concurrent #644 not merged. [#623](https://github.com/zheznanohana/nekodrop/issues/623) [#643](https://github.com/zheznanohana/nekodrop/issues/643) [#644](https://github.com/zheznanohana/nekodrop/issues/644) |
| MediaTek MT7927 / AMD RZ738 | 14C3:7927 14C3:6639 14C3:0738 | On demand | Silver | Experimental, one two-way setup.  |
| Realtek RTL8852CE | 10EC:C852 | On demand | Gold | Two-way on-demand tests.  |
| Realtek RTL8922AE | 10EC:8922 | On demand | Gold | 22–33 MB/s. Does not include 892B. [#256](https://github.com/zheznanohana/nekodrop/issues/256) |
| Realtek RTL8922AE-VS | 10EC:892B | On demand | Bronze | Separate ID. Needs two-way and restore tests. [#533](https://github.com/zheznanohana/nekodrop/issues/533) [#534](https://github.com/zheznanohana/nekodrop/issues/534) |
| Realtek RTL8852BE | 10EC:B852 | On demand | Silver | B852: 32–40 MB/s both ways on one device; confirm B85B separately.  |
| Realtek RTL8852BE · B85B | 10EC:B85B | On demand | Bronze | Built-in ID. Retest this variant separately.  |
| Realtek RTL8822CE | 10EC:C822 | On demand | Silver | One two-way setup. More samples needed.  |
| Realtek RTL8821CE | 10EC:C821 | On demand | Silver | Two-way Mac transfer confirmed on 3.5.0 Stable. [#565](https://github.com/zheznanohana/nekodrop/issues/565) |
| Realtek RTL8832CU / RTL8852CU · USB | 2357:0150 | On demand · USB | Gold | TP-Link, 200 MB both ways. [#531](https://github.com/zheznanohana/nekodrop/issues/531) |
| Realtek RTL8821CU · USB | 0BDA:C820 · MI_02 | On demand · USB | Silver | MI_02 only. Disable onboard MI_00 Bluetooth and use an external BLE adapter with peripheral support. [#525](https://github.com/zheznanohana/nekodrop/issues/525) [#599](https://github.com/zheznanohana/nekodrop/issues/599) |
| Realtek RTL8811CU · USB | 0BDA:C811 | On demand · USB | Silver | Wi-Fi only. Photos tested both ways; retest large files. [#614](https://github.com/zheznanohana/nekodrop/issues/614) |
| Intel AC 9560 · Jefferson Peak | 8086:A370 | On demand | In progress | Community prototype; two-way results, pending merge and regression. [#653](https://github.com/zheznanohana/nekodrop/issues/653) [#659](https://github.com/zheznanohana/nekodrop/issues/659) |
| Intel BE213 | 8086:E340 · 03148086 | Concurrent / On demand 🧪 | In progress | Only 03148086 tested on a community branch. Not merged. [#654](https://github.com/zheznanohana/nekodrop/issues/654) |
| Realtek ASUS USB-AC58 / RTL8812BU | 0B05:19AA | On demand · USB | In progress | Draft; needs a build and hardware tests. [#574](https://github.com/zheznanohana/nekodrop/issues/574) |
| AIC AIC8800D80 · USB | A69C:8D81 · MI_02 | On demand · USB | In progress | RX observed. Needs over-air TX confirmation on another device. [#630](https://github.com/zheznanohana/nekodrop/issues/630) |
| Intel AX211 · 4D40 | 8086:4D40 | — | Not supported | 00948086 is a candidate, not an A840 match. Testers wanted. [#655](https://github.com/zheznanohana/nekodrop/issues/655) |
| Intel AC 3165 · LAN | 8086:3165 | LAN | Not supported | LAN sharing only, no AWDL. [#494](https://github.com/zheznanohana/nekodrop/issues/494) |
| Intel AC 9260 / AC 9560 · legacy | 8086:2526 8086:9DF0 | — | Not supported | Legacy platforms, not Qu/QuZ.  |
| Intel BE211 · Lunar Lake WH | 8086:A840 | — | Not supported | Unported WH combination, not Panther Lake E440.  |
| Realtek RTL8851BE / RTL8852AE | 10EC:B851 10EC:8852 10EC:A85A | — | Not supported | Not the supported 8852BE / CE. [#624](https://github.com/zheznanohana/nekodrop/issues/624) |
| MediaTek MT7663 / MT7615 | 14C3:7663 14C3:7615 | — | Not supported | No matching backend yet.  |
| Qualcomm QCA6390 / WCN6855 / WCN7850 | 17CB:1101 17CB:1103 17CB:1107 | — | Not supported | New backend and MHI / QMI support required.  |
| Broadcom BCM43xx | 14E4:* | — | Not supported | No compatible user-mode implementation.  |
<!-- cards:end -->

## What the table terms mean

**"On demand only"** — this card's radio driver can do AirDrop but can't also stay connected to your router. If you pick "Wi-Fi and AirDrop together" in Settings, nekodrop still runs it as "Take the card when sharing". That's not a fault.

**"5 GHz only"** — under nekodrop's driver, these MediaTek cards can't get frames that need an acknowledgement out on 2.4 GHz, and every frame to a router needs one. So in Concurrent mode they can only join a router's 5 GHz band.

- If your router uses the same name for 2.4 GHz and 5 GHz, nekodrop joins the 5 GHz one automatically.
- If your Wi-Fi is **2.4 GHz only**, Concurrent mode can't connect. nekodrop then says "Running on demand: This Wi-Fi is 2.4 GHz only, and this card joins only 5 GHz beside AirDrop", gives the card back to Windows and runs on demand ([#162](https://github.com/zheznanohana/nekodrop/issues/162)). Fix: turn on your router's 5 GHz band, or just use On demand.
- On demand is not affected: everyday internet uses the vendor's Windows driver, and 2.4 GHz works normally.

## Getting a new card supported

Hardware owners can contribute test results without code. See [Card Lab](https://github.com/zheznanohana/nekodrop/blob/main/docs/CARD-LAB.md).

Each chip has to be debugged on real hardware, and the developers can only port cards they have. New cards mostly come from people who own one:

1. Submit the card's details with the [new card template](https://github.com/zheznanohana/nekodrop/issues/new?template=new_card.yml). The developers explain which port could work. If nobody takes it on, the issue is closed for now and can be reopened whenever someone does.
2. To do it yourself, follow the [guide to adding a card](https://github.com/zheznanohana/nekodrop/blob/main/docs/ADDING-A-CARD.md) and open a PR with a diagnostic report showing two-way AirDrop on real hardware. The repository includes an `add-wifi-card` skill for AI coding assistants, so you can try even if drivers are new to you.
3. To support a port by sponsoring, see [Sponsoring](https://github.com/zheznanohana/nekodrop/blob/main/docs/SPONSOR.md).

## If your card isn't detected

Cards are recognized by PCI ID. If yours belongs to a family above but isn't detected, go to **Settings → Card & advanced → Wi-Fi card**, choose the card and its model, and click **Use this model**. A wrong model may keep AirDrop from starting; choose **Automatic** to undo.

Full PCI ID and firmware lists: [Card compatibility](https://github.com/zheznanohana/nekodrop/blob/main/docs/COMPATIBILITY.md) and [Card status](https://github.com/zheznanohana/nekodrop/blob/main/docs/CARDS.md) in the repository.
