# Koleksi 20 Template Workflow n8n (Siap Import)

Semua file `.json` di folder ini kompatibel langsung dengan **n8n Web GUI** (`https://github.com/n8n-io/n8n`) di RustEnv (`http://127.0.0.1:5678/`) dan secara default sudah terhubung ke AI lokal RustEnv (`llama.cpp` di `http://127.0.0.1:8080/v1/chat/completions`, bisa diganti ke OpenAI/Gemini di node **Config**).

## Cara Import ke n8n Web GUI
1. Jalankan layanan **n8n** di RustEnv lalu klik **Buka GUI**.
2. Di n8n, klik **Add Workflow → menu `⋮` (kanan atas) → Import from File...**.
3. Pilih file `.json` dari folder ini, isi token/API key pada node **Config**, lalu klik **Test workflow** atau aktifkan **Active**.

## Daftar 20 Template

| # | Kategori | File Template |
|---|---|---|
| 1a | Posting Blog (`nursahid.com` Rust) | `01a-blog-auto-article-nursahid-rust.json` |
| 1b | Posting Blog (`nursahid.com` Rust) | `01b-blog-rss-news-curator-nursahid-rust.json` |
| 2a | FB, X & Threads + Gambar | `02a-social-crosspost-fb-x-threads-with-image.json` |
| 2b | FB, X & Threads + Gambar | `02b-social-content-calendar-sheets-to-fb-x-threads.json` |
| 3a | Reels, Shorts & TikTok | `03a-short-video-crosspost-reels-shorts-tiktok.json` |
| 3b | Reels, Shorts & TikTok | `03b-blog-to-short-video-script-render-publish.json` |
| 4a | Facebook Ads | `04a-facebook-ads-auto-campaign-creator.json` |
| 4b | Facebook Ads | `04b-ads-performance-monitor-roas-auto-pause.json` |
| 5a | Analisa Pasar & Flyer | `05a-market-analysis-flyer-diksa-nursahid-bimantara.json` |
| 5b | Analisa Pasar & Flyer | `05b-competitor-trend-scanner-auto-flyer-batch.json` |
| 6a | Cerita Pendek & Video | `06a-short-story-to-short-video-pipeline.json` |
| 6b | Cerita Pendek & Video | `06b-fable-kids-story-narration-video-maker.json` |
| 7a | Cerita Berseri | `07a-serialized-story-episode-generator-memory.json` |
| 7b | Cerita Berseri | `07b-serialized-story-to-video-series-planner.json` |
| 8a | Trend Trading | `08a-trading-trend-scanner-crypto-forex-indicators.json` |
| 8b | Trend Trading | `08b-trading-news-sentiment-whale-trend-radar.json` |
| 9a | Buy-Sell Trading | `09a-tradingview-webhook-buy-sell-binance-risk-guard.json` |
| 9b | Buy-Sell Trading | `09b-dca-auto-buy-take-profit-sell-bot.json` |
| 10a | Bot WA & Telegram Group | `10a-whatsapp-group-ai-cs-bot-waha-evolution.json` |
| 10b | Bot WA & Telegram Group | `10b-telegram-group-ai-moderator-qa-bot.json` |
