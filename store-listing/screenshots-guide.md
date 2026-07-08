# Screenshots Guide

## Required Screenshots

Edge Add-ons allows up to 6 screenshots. Recommended sizes:
- **640 x 480 pixels** (small)
- **1280 x 800 pixels** (large, recommended)

## Suggested Screenshots

### 1. Main Interface - Floating Button
**Content:** Show a video page (e.g., YouTube) with the floating download button visible.
**Purpose:** Demonstrate the primary user interaction.

### 2. Quality Selection Menu
**Content:** Show the quality selection dropdown with different options (4K, 1080p, 720p, etc.).
**Purpose:** Highlight the multiple quality options available.

### 3. Download Progress Window
**Content:** Show the download progress window with a download in progress.
**Purpose:** Show the download management feature.

### 4. Right-click Context Menu
**Content:** Show the right-click menu with the "Download with Koru" option.
**Purpose:** Demonstrate alternative download method.

### 5. Supported Platforms (Optional)
**Content:** Show logos or screenshots of supported platforms (YouTube, Bilibili, Douyin, etc.).
**Purpose:** Highlight platform support.

## How to Take Screenshots

1. Start the extension in development mode:
   ```bash
   cd extension
   pnpm build
   ```

2. Load the extension in Edge:
   - Open `edge://extensions/`
   - Enable "Developer mode"
   - Click "Load unpacked" and select the `extension/dist` folder

3. Navigate to a supported video site and take screenshots using:
   - Windows: `Win + Shift + S` (Snipping Tool)
   - Or use Edge's built-in screenshot tool

4. Save screenshots in PNG format with descriptive names.

## File Naming Convention

```
screenshot-01-main-interface.png
screenshot-02-quality-selection.png
screenshot-03-download-progress.png
screenshot-04-context-menu.png
```

## Upload to Edge Add-ons

1. Go to Partner Center → Store Listings
2. Click "Edit details" for your language
3. Upload screenshots in the "Screenshots" section
4. Use "Duplicate" to copy screenshots to other languages
