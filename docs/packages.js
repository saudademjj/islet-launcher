// The local preview does not fetch release metadata or open the user's files.
const Packages = (() => {
  'use strict';

  const symbols = {
    win: 'M1 2h6v5H1zM9 1h6v6H9zM1 9h6v5H1zM9 9h6v6H9z',
    mac: 'M8 4V2h1V1h3v2h-1v1zM2 6h1V5h3v1h3V5h4v1h1v1h-2v1h-1v3h1v1h2v1h-1v2h-3v-1H7v1H4v-1H3v-2H2z',
    linux: 'M6 1h4v1h1v4h1v2h1v2h1v3h1v2h-4v-1H5v1H1v-2h1v-3h1V8h1V6h1V2h1zM6 4v1h1V4zm3 0v1h1V4zM7 6v1h2V6zM6 8v2H5v2h1v1h4v-1h1v-2h-1V8z',
    download: 'M7 1h2v7h2V6h2v3h-2v2H9v2H7v-2H5V9H3V6h2v2h2zM1 12h2v2h10v-2h2v4H1z',
    hash: 'M4 1h2v3h4V1h2v3h3v2h-3v4h3v2h-3v3h-2v-3H6v3H4v-3H1v-2h3V6H1V4h3zM6 6v4h4V6z',
    box: 'M1 2h14v4h-1v8H2V6H1zM3 4v1h10V4zM4 7v5h8V7zM6 8h4v2H6z',
    copy: 'M1 1h10v2H3v8H1zM5 5h10v10H5zM7 7v6h6V7z'
  };
  const icon = (name, size = 16) => `<svg width="${size}" height="${size}" viewBox="0 0 16 16" shape-rendering="crispEdges" fill-rule="evenodd" fill="currentColor" aria-hidden="true"><path d="${symbols[name]}"/></svg>`;
  const systems = {win: 'Windows', mac: 'macOS', linux: 'Linux'};
  const variants = {
    mac: ['arm64.dmg','x86_64.dmg'],
    win: ['x64-setup.exe','arm64-setup.exe','x64-portable.exe','arm64-portable.exe'],
    linux: ['x86_64.AppImage','aarch64.AppImage','amd64.deb','arm64.deb']
  };
  const arm = key => /^(arm64|aarch64)/.test(key);

  function mount({root,zh,os,arch}) {
    const t = (en,cn) => zh ? cn : en;
    const {files,tag,repo} = Release;
    const initial = Object.hasOwn(systems,os) ? os : 'win';
    const build = {};
    for (const key of Object.keys(variants)) {
      const preferArm = key === initial ? arch === 'arm' : key === 'mac';
      build[key] = variants[key].find(pkg => arm(pkg) === preferArm);
    }
    let system = initial;
    const requirements = {
      win: t('64-bit Windows 10 or 11','64 位 Windows 10 或 11'),
      mac: t('macOS 12 or later','macOS 12 或更新版本'),
      linux: t('Experimental · Requires WebKitGTK 4.1','实验性支持 · 需要 WebKitGTK 4.1')
    };
    function optionLabel(key){
      if(key.endsWith('.dmg')){
        const model=arm(key)?t('Apple silicon','Apple 芯片'):'Intel';
        return `<span>${model}</span><span class="pkg-cpu">${arm(key)?'ARM64':'x86_64'}</span>`;
      }
      const format=key.endsWith('-setup.exe')?t('installer','安装版')
        :key.endsWith('-portable.exe')?t('portable','免安装版')
        :key.endsWith('.AppImage')?'AppImage':'.deb';
      return `<span>${arm(key)?'ARM64':'x64'} <span class="pkg-format">${format}</span></span>`;
    }
    const guide = `${repo}/blob/main/docs/INSTALL${zh?'':'.en'}.md`;
    const sums = `${repo}/releases/download/${tag}/SHA256SUMS.txt`;
    const ext = (url,label) => `<a class="pkg-ext" target="_blank" rel="noopener noreferrer" href="${url}">${label} ↗</a>`;
    const code = (value,label) => `<div class="pkg-snippet">
      <div class="pkg-cap"><strong>${label}</strong>
      <button class="pkg-copy" type="button" data-pkg-copy aria-label="${t('Copy ','复制')+label}">${icon('copy',14)} ${t('Copy','复制')}</button></div>
      <code dir="ltr">${value}</code><span role="status"></span></div>`;

    function verification(system,key,name) {
      const file=files[key];
      const command = system === 'win' ? `(Get-FileHash .\\${name} -Algorithm SHA256).Hash`
        : system === 'linux' ? `sha256sum ${name}` : `shasum -a 256 ${name}`;
      const hash = /^sha256:([0-9a-f]{64})$/i.exec(file.digest)?.[1];
      return `<div class="pkg-guide">${t('Open the download folder in your terminal. Run this command and compare all 64 characters with the expected value.','在安装包所在文件夹打开终端，运行以下命令，逐位核对全部 64 个字符。')}
        ${code(command,system==='win'?'PowerShell':t('Terminal','终端'))}
        ${hash ? code(hash,t('Expected SHA-256','预期 SHA-256')) : ''}
        <div>${t('If the values differ, do not open the file.','如果校验值不同，请勿打开文件。')} ${ext(sums,'SHA256SUMS.txt')}</div></div>`;
    }
    function installation(system,key,name) {
      let steps;
      if(system==='mac') {
        steps = [
          t('Open the .dmg and drag Islet into Applications.','打开 .dmg，将「Islet」拖入「应用程序」。'),
          t('Launch Islet from Applications so it can update itself.','从「应用程序」启动草岛，以便使用应用内更新。')
        ];
      } else if (system==='win') {
        steps = key.endsWith('-portable.exe') ? [
          t('Save the portable .exe in a writable folder and double-click it.','将免安装版 .exe 放在可写的文件夹中，双击运行。'),
          t('If it won’t open, check that the WebView2 Runtime is installed.','若无法启动，请检查是否已安装 WebView2 运行时。')
        ] : [
          t('Double-click the installer and follow the prompts. No administrator rights are needed.','双击安装程序，按提示完成安装。无需管理员权限。'),
          t('The installer downloads WebView2 if it’s missing.','若系统缺少 WebView2，安装程序会自动下载。')
        ];
      } else {
        steps = [
          t('In the download folder, run the command below.','在安装包所在文件夹中运行以下命令。')+
            code(key.endsWith('.deb')?`sudo apt install ./${name}`:`chmod +x ${name}`,t('Terminal','终端')),
          key.endsWith('.deb') ? t('Launch Islet from your applications menu.','从应用程序菜单启动草岛。') :
            t('Open the AppImage to launch Islet.','打开 AppImage 启动草岛。'),
          t('Run GNOME Keyring or KWallet to stay signed in.','请运行 GNOME 钥匙圈或 KWallet 来保存登录状态。')
        ];
      }
      const filename = system==='linux'?'':code(name,t('Downloaded file','安装包文件名'));
      return `<div class="pkg-guide">${filename}<ol>${steps.map(step=>`<li>${step}</li>`).join('')}</ol>
        ${ext(guide,t('Installation guide','完整安装指南'))}</div>`;
    }

    // Stack each set of alternatives in one grid cell. The browser sizes the
    // open rows for the current width, language and fonts, even before a tab
    // is selected. Closed details take no space beyond their summary.
    const guides = render => Object.entries(variants).flatMap(([os,keys]) =>
      keys.map(key => `<div data-guide="${key}" inert>${render(os,key,files[key].url.split('/').pop())}</div>`)
    ).join('');
    root.innerHTML = `<div class="pkg-tabs" role="tablist" aria-label="${t('Operating system','操作系统')}">
        ${Object.entries(systems).map(([key,label])=>`<button type="button" role="tab" id="pkg-tab-${key}" aria-controls="pkg-panel" data-pkg-os="${key}">${icon(key)}${label}</button>`).join('')}
      </div>
      <div id="pkg-panel" class="pkg-panel" role="tabpanel">
        <div class="pkg-need pkg-stack">${Object.entries(requirements).map(([os,text])=>
          `<span data-requirement="${os}" inert>${text}</span>`).join('')}</div>
        <div class="pkg-choice" role="group" aria-label="${t('Package','选择安装包')}"></div>
        <div class="pkg-link" aria-live="polite"></div>
        <div class="pkg-notice">${t('These packages aren’t code-signed. Your system may show a warning the first time you open Islet.','安装包尚未进行系统代码签名，首次打开时可能出现安全提示。')}</div>
        <details class="pkg-detail">
          <summary>${icon('hash')} ${t('Verify SHA-256','核对 SHA-256')}</summary>
          <div class="pkg-verify pkg-stack">${guides(verification)}</div>
        </details>
        <details class="pkg-detail">
          <summary>${icon('box')} <span class="pkg-how"></span></summary>
          <div class="pkg-install pkg-stack">${guides(installation)}</div>
        </details>
      </div>`;
    const find = selector => root.querySelector(selector);
    const tabs = [...root.querySelectorAll('[data-pkg-os]')];
    function setBuild(key) {
      const file = files[key], name = file.url.split('/').pop();
      build[system] = key;
      root.querySelectorAll('[data-pkg-file]').forEach(btn=>{
        btn.setAttribute('aria-pressed',String(btn.dataset.pkgFile===key));
      });
      const format = key.endsWith('.AppImage') ? 'AppImage' : '.'+key.split('.').pop();
      find('.pkg-link').innerHTML = `<a class="pkg-download" href="${file.url}" title="${name}"
        aria-label="${t('Download','下载')} ${name} · ${file.size}">
        ${icon('download',19)}<b>${t('Download ','下载 ')}${format}</b><span>${file.size}</span></a>`;
      root.querySelectorAll('[data-guide]').forEach(guide=>{
        guide.toggleAttribute('inert',guide.dataset.guide!==key);
      });
    }
    function setSystem(key) {
      system=key;
      for (const tab of tabs) {
        const selected = tab.dataset.pkgOs===system;
        tab.setAttribute('aria-selected',String(selected));
        tab.tabIndex=selected?0:-1;
      }
      find('.pkg-panel').setAttribute('aria-labelledby','pkg-tab-'+system);
      root.querySelectorAll('[data-requirement]').forEach(row=>{
        row.toggleAttribute('inert',row.dataset.requirement!==system);
      });
      find('.pkg-how').textContent=t(`Install on ${systems[system]}`,`在 ${systems[system]} 上安装`);
      const choices=find('.pkg-choice');
      choices.classList.toggle('mac-models',system==='mac');
      choices.innerHTML = variants[system].map(key =>
        `<button type="button" data-pkg-file="${key}">${optionLabel(key)}</button>`).join('');
      setBuild(build[system]);
    }
    async function copy(btn) {
      const snippet=btn.closest('.pkg-snippet'), value=snippet.querySelector('code');
      const feedback=snippet.querySelector('[role=status]');
      try {
        await navigator.clipboard.writeText(value.textContent);
        feedback.textContent=t('Copied','已复制');
      } catch {
        // Some browsers block clipboard writes from file://. Keep manual copy available.
        const selection=window.getSelection();
        selection?.selectAllChildren(value);
        feedback.textContent=t('Copy the selected text manually.','请手动复制选中的文字。');
      }
    }
    find('.pkg-tabs').onkeydown=e=>{
      const i=tabs.indexOf(e.target);
      if(i<0)return;
      const n=tabs.length;
      const next={ArrowRight:(i+1)%n,ArrowLeft:(i+n-1)%n,Home:0,End:n-1}[e.key];
      if(next===undefined)return;
      e.preventDefault();
      setSystem(tabs[next].dataset.pkgOs);
      tabs[next].focus();
    };
    root.onclick=e=>{
      const btn=e.target.closest('button');
      if(!btn)return;
      if(btn.dataset.pkgOs) setSystem(btn.dataset.pkgOs);
      else if(btn.dataset.pkgFile) setBuild(btn.dataset.pkgFile);
      else if(btn.hasAttribute('data-pkg-copy'))copy(btn);
    };
    setSystem(initial);
  }
  return {mount};
})();
