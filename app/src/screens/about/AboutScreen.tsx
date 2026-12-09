import { useState, useEffect, type FC } from 'react';
import { getVersion } from '@tauri-apps/api/app';
import { useStore } from '../../store';
import { S } from '../../strings';
import { api } from '../../lib/tauri';
import { LabelCaps } from '../../components/ui/LabelCaps';
import { Button } from '../../components/ui/Button';

interface ComponentLicense {
  name: string;
  role: string;
  version: string;
  license: string;
  url: string;
  text: string;
}

const LICENSES: ComponentLicense[] = [
  {
    name: 'FFmpeg & FFprobe',
    role: 'Media inspection, filtering & encoding engine',
    version: '6.1+',
    license: 'GPL v3.0 / LGPL v2.1+',
    url: 'https://ffmpeg.org',
    text: `FFmpeg is licensed under the GNU Lesser General Public License (LGPL) version 2.1 or later. However, builds that include certain software options (such as libx264, libx265) are licensed under the GNU General Public License (GPL) version 3.0.
FrameForge executes FFmpeg as an independent external process via standard IPC and does not link against FFmpeg code directly.
Source code and build instructions for FFmpeg can be found at https://ffmpeg.org.`,
  },
  {
    name: 'Tauri',
    role: 'Desktop application shell & secure bridge',
    version: '2.x',
    license: 'MIT / Apache-2.0',
    url: 'https://tauri.app',
    text: `Copyright 2019-present Tauri Programme within The Commons Conservancy.
Licensed under the Apache License, Version 2.0 or MIT License at your option.`,
  },
  {
    name: 'React & React DOM',
    role: 'User interface rendering',
    version: '19.x',
    license: 'MIT',
    url: 'https://react.dev',
    text: `MIT License
Copyright (c) Meta Platforms, Inc. and affiliates.
Permission is hereby granted, free of charge, to any person obtaining a copy of this software and associated documentation files...`,
  },
  {
    name: 'Tailwind CSS',
    role: 'Design system styling',
    version: '4.x',
    license: 'MIT',
    url: 'https://tailwindcss.com',
    text: `MIT License
Copyright (c) Tailwind Labs, Inc.
Permission is hereby granted, free of charge, to any person obtaining a copy...`,
  },
  {
    name: 'Zustand',
    role: 'Client state management',
    version: '5.x',
    license: 'MIT',
    url: 'https://github.com/pmndrs/zustand',
    text: `MIT License
Copyright (c) 2019 Paul Henschel
Permission is hereby granted, free of charge...`,
  },
  {
    name: 'Inter & Inter Tight',
    role: 'Primary & display typography',
    version: 'Variable',
    license: 'SIL Open Font License 1.1',
    url: 'https://rsms.me/inter/',
    text: `SIL OPEN FONT LICENSE Version 1.1 - 26 February 2007
Copyright (c) 2016-2024 The Inter Project Authors.`,
  },
  {
    name: 'JetBrains Mono',
    role: 'Monospace data & code typography',
    version: 'Variable',
    license: 'Apache-2.0',
    url: 'https://www.jetbrains.com/lp/mono/',
    text: `Licensed under the Apache License, Version 2.0 (the "License");
Copyright 2020 JetBrains s.r.o.`,
  },
  {
    name: 'Lucide',
    role: 'Vector iconography',
    version: '1.x',
    license: 'ISC',
    url: 'https://lucide.dev',
    text: `ISC License
Copyright (c) for portions of Lucide are held by Cole Bemis 2013-2022 as part of Feather (MIT). All other copyright (c) 2022-present Lucide Contributors.`,
  },
];

export const AboutScreen: FC = () => {
  const tools = useStore((s) => s.tools);
  const [appVersion, setAppVersion] = useState('0.1.0');
  const [showLicenses, setShowLicenses] = useState(false);
  const [licensesText, setLicensesText] = useState<string>('');
  const [cliPath, setCliPath] = useState<string>('frameforge-cli.exe');
  const [copiedCli, setCopiedCli] = useState(false);

  useEffect(() => {
    getVersion()
      .then((ver) => setAppVersion(ver))
      .catch(() => setAppVersion('0.1.0'));

    api
      .getCliPath()
      .then((p) => {
        if (p) setCliPath(p);
      })
      .catch(() => {});

    fetch('/THIRD_PARTY_LICENSES.md')
      .then((res) => (res.ok ? res.text() : ''))
      .then((text) => setLicensesText(text))
      .catch(() => setLicensesText(''));
  }, []);

  const handleCopyCliPath = () => {
    navigator.clipboard?.writeText(cliPath).then(() => {
      setCopiedCli(true);
      setTimeout(() => setCopiedCli(false), 1800);
    }).catch(() => {});
  };

  const ffmpegVersion = tools?.ffmpeg?.version ?? '7.1';

  return (
    <div className="flex flex-1 min-w-0 h-full overflow-y-auto bg-canvas p-8">
      <div className="flex flex-col gap-6 w-full max-w-2xl">
        {/* Header */}
        <div className="flex items-center gap-4 pb-4 border-b border-line">
          <div
            className="w-12 h-12 rounded-card bg-raised flex items-center justify-center text-gold"
            aria-hidden="true"
          >
            <svg width="24" height="24" viewBox="0 0 24 24" role="img" aria-label={S.empty.brand}>
              <path
                d="M3 8V3h5M16 3h5v5M21 16v5h-5M8 21H3v-5"
                fill="none"
                stroke="currentColor"
                strokeWidth="1.6"
                strokeLinecap="round"
              />
              <rect x="9" y="9" width="6" height="6" rx="1" fill="currentColor" />
            </svg>
          </div>
          <div>
            <h1 className="m-0 font-display text-[26px] font-normal text-text">
              {S.empty.brand}
            </h1>
            <p className="m-0 font-mono text-[13px] text-text-muted">
              v{appVersion}
            </p>
          </div>
        </div>

        {/* Taglines */}
        <p className="text-[14px] text-text leading-relaxed m-0">
          {S.about.tagline}
        </p>
        <p className="text-[13px] text-text-muted leading-relaxed m-0">
          {S.about.localOnly}
        </p>
        <div className="flex flex-wrap items-center gap-2 text-[12px] text-text-muted">
          <span>{S.about.commandLineLabel}</span>
          <code className="font-mono text-text selectable">{cliPath}</code>
          <span>·</span>
          <button
            type="button"
            onClick={handleCopyCliPath}
            className="text-[12px] text-ivory hover:underline cursor-pointer bg-transparent border-0 p-0 focus-visible:outline-2 focus-visible:outline-ivory focus-visible:outline-offset-2"
          >
            {copiedCli ? S.about.copiedPath : S.about.copyPath}
          </button>
        </div>

        {/* Component Table */}
        <div className="p-4 rounded-card bg-raised flex flex-col gap-3 border border-line mt-2">
          <div className="flex items-center justify-between">
            <LabelCaps>{S.about.componentsHeader}</LabelCaps>
            <Button
              variant="secondary"
              onClick={() => setShowLicenses(!showLicenses)}
              className="text-[12px] h-7 px-2.5"
            >
              {showLicenses ? 'Hide licenses' : 'View licenses'}
            </Button>
          </div>

          <div className="flex items-center justify-between text-[13px] border-b border-line pb-2.5 pt-1">
            <div className="flex flex-col">
              <span className="text-text font-medium">{S.about.ffmpegEngine}</span>
              <span className="text-[12px] text-text-muted">External executable · GPL v3.0</span>
            </div>
            <span className="font-mono text-[12px] text-text">
              {ffmpegVersion}
            </span>
          </div>

          <div className="flex items-center justify-between text-[13px] border-b border-line pb-2.5">
            <div className="flex flex-col">
              <span className="text-text font-medium">{S.about.tauriLabel}</span>
              <span className="text-[12px] text-text-muted">Rust engine bridge · MIT / Apache-2.0</span>
            </div>
            <span className="font-mono text-[12px] text-text">v2.12</span>
          </div>

          <div className="flex items-center justify-between text-[13px]">
            <div className="flex flex-col">
              <span className="text-text font-medium">{S.about.frontendLabel}</span>
              <span className="text-[12px] text-text-muted">React 19 + Tailwind CSS 4 · MIT</span>
            </div>
            <span className="font-mono text-[12px] text-text">v19.1</span>
          </div>
        </div>

        {/* Full Licenses Panel */}
        {showLicenses && (
          <div className="p-4 rounded-card bg-raised border border-line flex flex-col gap-4 max-h-[380px] overflow-y-auto">
            <LabelCaps>Third-Party Licenses & Notices</LabelCaps>
            {licensesText ? (
              <pre className="font-mono text-[11px] text-text-faint bg-canvas p-3 rounded-[6px] border border-line overflow-x-auto whitespace-pre-wrap leading-relaxed">
                {licensesText}
              </pre>
            ) : (
              LICENSES.map((lic) => (
                <div key={lic.name} className="flex flex-col gap-1 border-b border-line/50 pb-3 last:border-b-0">
                  <div className="flex items-center justify-between">
                    <span className="text-[13px] font-medium text-text">{lic.name}</span>
                    <span className="font-mono text-[11px] text-text-faint">{lic.license}</span>
                  </div>
                  <span className="text-[11px] text-text-muted">{lic.role}</span>
                  <pre className="font-mono text-[11px] text-text-faint bg-canvas p-2.5 rounded-[6px] border border-line overflow-x-auto whitespace-pre-wrap leading-relaxed mt-1">
                    {lic.text}
                  </pre>
                </div>
              ))
            )}
          </div>
        )}
      </div>
    </div>
  );
};
