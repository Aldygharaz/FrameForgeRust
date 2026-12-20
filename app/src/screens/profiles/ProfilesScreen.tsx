import { useState, useEffect, type FC } from 'react';
import { open, save, confirm } from '@tauri-apps/plugin-dialog';
import { openUrl } from '@tauri-apps/plugin-opener';
import { useStore } from '../../store';
import { S } from '../../strings';
import { api, isFixturesMode } from '../../lib/tauri';
import type { ProfileDetail } from '../../types/ProfileDetail';
import type { ProfileSummary } from '../../types/ProfileSummary';

export const ProfilesScreen: FC = () => {
  const profiles = useStore((s) => s.profiles);
  const setProfiles = useStore((s) => s.setProfiles);
  const selectedProfileId = useStore((s) => s.selectedProfileId);
  const setSelectedProfileId = useStore((s) => s.setSelectedProfileId);

  const [searchQuery, setSearchQuery] = useState('');
  const [activeProfileId, setActiveProfileId] = useState<string | null>(
    selectedProfileId ?? profiles[0]?.id ?? null
  );
  const [profileDetail, setProfileDetail] = useState<ProfileDetail | null>(null);
  const [loadingDetail, setLoadingDetail] = useState(false);
  const [errorMessage, setErrorMessage] = useState<string | null>(null);
  const [pinNotice, setPinNotice] = useState<string | null>(null);

  // Sync activeProfileId when profiles load or change
  useEffect(() => {
    if (!activeProfileId && profiles.length > 0) {
      setActiveProfileId(profiles[0].id);
    }
  }, [profiles, activeProfileId]);

  // Load profile detail when activeProfileId changes
  useEffect(() => {
    if (!activeProfileId) {
      setProfileDetail(null);
      return;
    }

    let active = true;
    setLoadingDetail(true);

    api
      .getProfile(activeProfileId)
      .then((detail) => {
        if (active) {
          setProfileDetail(detail);
          setLoadingDetail(false);
        }
      })
      .catch((err) => {
        if (active) {
          console.warn('Failed to load profile detail:', err);
          setLoadingDetail(false);
        }
      });

    return () => {
      active = false;
    };
  }, [activeProfileId]);

  const pinnedCount = profiles.filter((p) => p.pinned && p.enabled).length;

  const handleTogglePin = async (profile: ProfileSummary, e: React.MouseEvent) => {
    e.stopPropagation();
    const newPinned = !profile.pinned;
    if (newPinned && pinnedCount >= 5) {
      setPinNotice('Maximum 5 destinations can be pinned.');
      setTimeout(() => setPinNotice(null), 3000);
      return;
    }
    setPinNotice(null);

    try {
      const updated = await api.setProfileFlags(
        profile.id,
        profile.enabled,
        newPinned
      );
      setProfiles(profiles.map((p) => (p.id === updated.id ? updated : p)));
    } catch (err: unknown) {
      setErrorMessage(
        err instanceof Error ? err.message : 'Failed to update pin flag.'
      );
    }
  };

  const handleToggleEnabled = async (profile: ProfileSummary, e: React.MouseEvent) => {
    e.stopPropagation();
    try {
      const updated = await api.setProfileFlags(
        profile.id,
        !profile.enabled,
        profile.pinned
      );
      setProfiles(profiles.map((p) => (p.id === updated.id ? updated : p)));
    } catch (err: unknown) {
      setErrorMessage(
        err instanceof Error ? err.message : 'Failed to toggle profile enabled state.'
      );
    }
  };

  const handleImport = async () => {
    setErrorMessage(null);
    try {
      let selectedPath: string | null = null;
      if (isFixturesMode) {
        setErrorMessage('Import is disabled in fixtures mode.');
        return;
      }

      const res = await open({
        multiple: false,
        filters: [{ name: 'JSON Profiles', extensions: ['json'] }],
      });
      if (res && typeof res === 'string') {
        selectedPath = res;
      }

      if (selectedPath) {
        const imported = await api.importProfile(selectedPath);
        const refreshed = await api.listProfiles();
        setProfiles(refreshed);
        setActiveProfileId(imported.id);
      }
    } catch (err: unknown) {
      setErrorMessage(
        err instanceof Error ? err.message : 'Failed to import profile.'
      );
    }
  };

  const handleExport = async () => {
    if (!activeProfileId) return;
    setErrorMessage(null);
    try {
      if (isFixturesMode) {
        setErrorMessage('Export is disabled in fixtures mode.');
        return;
      }

      const savePath = await save({
        defaultPath: `${activeProfileId}.json`,
        filters: [{ name: 'JSON Profile', extensions: ['json'] }],
      });

      if (savePath) {
        await api.exportProfile(activeProfileId, savePath);
      }
    } catch (err: unknown) {
      setErrorMessage(
        err instanceof Error ? err.message : 'Failed to export profile.'
      );
    }
  };

  const handleReset = async () => {
    try {
      if (isFixturesMode) {
        setErrorMessage('Reset is disabled in fixtures mode.');
        return;
      }

      const confirmed = await confirm(
        'Reset all profiles to built-in defaults? Any imported overrides and flag changes will be removed.',
        { title: 'Reset Profiles', kind: 'warning' }
      );

      if (confirmed) {
        const resetList = await api.resetProfiles();
        setProfiles(resetList);
        if (resetList.length > 0) {
          setActiveProfileId(resetList[0].id);
        }
      }
    } catch (err: unknown) {
      setErrorMessage(
        err instanceof Error ? err.message : 'Failed to reset profiles.'
      );
    }
  };

  const handleOpenSource = async (url: string) => {
    try {
      await openUrl(url);
    } catch (err) {
      console.warn('Failed to open URL:', err);
    }
  };

  // Filter profiles based on search query
  const filteredProfiles = profiles.filter((p) => {
    const q = searchQuery.toLowerCase().trim();
    if (!q) return true;
    return (
      p.name.toLowerCase().includes(q) ||
      p.platform.toLowerCase().includes(q) ||
      p.placement.toLowerCase().includes(q) ||
      p.context_label.toLowerCase().includes(q)
    );
  });

  return (
    <div className="flex flex-1 min-w-0 h-full overflow-hidden bg-canvas">
      {/* Left Column: Profiles List */}
      <div className="w-[380px] shrink-0 border-r border-line flex flex-col h-full overflow-hidden">
        {/* Header */}
        <div className="p-[24px_24px_16px] border-b border-line flex flex-col gap-[14px]">
          <div className="flex items-center justify-between">
            <h1 className="font-display text-[26px] font-normal tracking-[-0.02em] text-text">
              {S.nav.profiles}
            </h1>
            <div className="flex items-center gap-[6px]">
              <button
                type="button"
                onClick={handleImport}
                className="px-[10px] py-[6px] rounded-[8px] border border-line text-[12px] text-text hover:bg-raised transition-colors cursor-pointer select-none"
              >
                Import
              </button>
              <button
                type="button"
                onClick={handleReset}
                className="px-[10px] py-[6px] rounded-[8px] border border-line text-[12px] text-text-muted hover:text-warn hover:bg-raised transition-colors cursor-pointer select-none"
              >
                Reset
              </button>
            </div>
          </div>

          {/* Search Input */}
          <input
            type="text"
            value={searchQuery}
            onChange={(e) => setSearchQuery(e.target.value)}
            placeholder="Search profiles…"
            className="w-full px-[12px] py-[8px] bg-raised border border-line rounded-[10px] text-[13px] text-text placeholder:text-text-muted outline-none focus:border-ivory transition-colors"
          />

          {pinNotice && (
            <div className="text-[12px] text-warn">{pinNotice}</div>
          )}

          {errorMessage && (
            <div className="text-[12px] text-action">{errorMessage}</div>
          )}
        </div>

        {/* Profile List Rows */}
        <div className="flex-1 overflow-y-auto p-[12px] flex flex-col gap-[4px]">
          {filteredProfiles.map((p) => {
            const isSelected = p.id === activeProfileId;
            return (
              <div
                key={p.id}
                onClick={() => {
                  setActiveProfileId(p.id);
                  setSelectedProfileId(p.id);
                }}
                className={`flex flex-col gap-[6px] p-[10px_12px] rounded-[10px] border cursor-pointer select-none transition-colors ${
                  isSelected
                    ? 'bg-[#1C1F24] border-[#3A3F47]'
                    : 'bg-transparent border-transparent hover:bg-raised'
                }`}
              >
                {/* Row 1: Name ↔ Controls */}
                <div className="flex items-center justify-between gap-[8px]">
                  <span className="text-[13px] font-medium text-text truncate">
                    {p.name}
                  </span>

                  <div className="flex items-center gap-[8px] shrink-0">
                    {/* Pin Star button */}
                    <button
                      type="button"
                      title={p.pinned ? 'Unpin destination' : 'Pin destination'}
                      onClick={(e) => handleTogglePin(p, e)}
                      className={`text-[14px] cursor-pointer transition-colors ${
                        p.pinned
                          ? 'text-gold hover:text-ivory'
                          : 'text-text-faint hover:text-text-muted'
                      }`}
                    >
                      ★
                    </button>

                    {/* Enable toggle switch */}
                    <button
                      type="button"
                      title={p.enabled ? 'Disable profile' : 'Enable profile'}
                      onClick={(e) => handleToggleEnabled(p, e)}
                      className={`w-[32px] h-[18px] rounded-full p-[2px] transition-colors cursor-pointer flex items-center ${
                        p.enabled ? 'bg-pass justify-end' : 'bg-line justify-start'
                      }`}
                    >
                      <span className="w-[14px] h-[14px] rounded-full bg-ivory shadow-xs" />
                    </button>
                  </div>
                </div>

                {/* Row 2: Placement & Context ↔ Version & Date */}
                <div className="flex items-center justify-between text-[12px] text-text-muted gap-[8px]">
                  <span className="truncate">{p.context_label}</span>
                  <span className="font-mono text-[11px] shrink-0 text-text-faint">
                    v{p.version}
                    {p.last_verified ? ` · ${p.last_verified}` : ''}
                  </span>
                </div>
              </div>
            );
          })}
        </div>
      </div>

      {/* Right Column: Profile Detail */}
      <div className="flex-1 h-full overflow-y-auto p-[28px_36px] flex flex-col gap-[28px]">
        {loadingDetail && !profileDetail && (
          <div className="py-12 text-center text-text-muted text-[13px]">
            Loading profile details…
          </div>
        )}

        {profileDetail && (
          <>
            {/* Header section */}
            <div className="flex items-start justify-between gap-[16px] pb-[20px] border-b border-line">
              <div className="flex flex-col gap-[4px]">
                <div className="flex items-center gap-[8px]">
                  <span className="text-[11px] uppercase tracking-[0.08em] text-text-muted font-medium">
                    {profileDetail.summary.platform} · {profileDetail.summary.placement}
                  </span>
                  {profileDetail.summary.is_builtin ? (
                    <span className="px-[6px] py-[1px] rounded bg-raised text-[10px] text-text-muted font-mono">
                      Built-in
                    </span>
                  ) : (
                    <span className="px-[6px] py-[1px] rounded bg-pass/20 text-pass text-[10px] font-mono">
                      Custom
                    </span>
                  )}
                </div>

                <h2 className="font-display text-[26px] font-normal tracking-[-0.02em] text-text">
                  {profileDetail.summary.name}
                </h2>

                <div className="flex items-center gap-[12px] text-[12px] text-text-muted mt-1">
                  <span>{profileDetail.summary.context_label}</span>
                  <span>·</span>
                  <span className="font-mono text-[11px]">
                    Schema v1
                  </span>
                  {profileDetail.summary.last_verified && (
                    <>
                      <span>·</span>
                      <span className="font-mono text-[11px]">
                        Verified {profileDetail.summary.last_verified}
                      </span>
                    </>
                  )}
                </div>
              </div>

              {/* Export Button */}
              <button
                type="button"
                onClick={handleExport}
                className="px-[12px] py-[8px] rounded-[10px] border border-line text-[12px] text-text hover:bg-raised transition-colors cursor-pointer select-none shrink-0"
              >
                Export JSON
              </button>
            </div>

            {/* Verification Notes */}
            {profileDetail.summary.verification_notes && (
              <div className="flex flex-col gap-[8px] p-[16px] rounded-[12px] bg-raised border border-line">
                <span className="text-[11px] uppercase tracking-[0.08em] text-text-muted font-medium">
                  Verification Notes
                </span>
                <p className="text-[13px] text-text leading-relaxed whitespace-pre-line">
                  {profileDetail.summary.verification_notes}
                </p>
              </div>
            )}

            {/* Sources */}
            {profileDetail.summary.sources.length > 0 && (
              <div className="flex flex-col gap-[10px]">
                <span className="text-[11px] uppercase tracking-[0.08em] text-text-muted font-medium">
                  Documentation & Sources
                </span>
                <div className="flex flex-col gap-[6px]">
                  {profileDetail.summary.sources.map((src, i) => (
                    <div
                      key={i}
                      className="flex items-center justify-between p-[8px_12px] rounded-[8px] bg-raised text-[12px]"
                    >
                      <span className="text-text font-medium">{src.title}</span>
                      <button
                        type="button"
                        onClick={() => handleOpenSource(src.url)}
                        className="text-ivory hover:underline truncate max-w-[420px] font-mono text-[11px] cursor-pointer"
                      >
                        {src.url}
                      </button>
                    </div>
                  ))}
                </div>
              </div>
            )}

            {/* Rules Table */}
            <div className="flex flex-col gap-[12px]">
              <span className="text-[11px] uppercase tracking-[0.08em] text-text-muted font-medium">
                Rules & Tolerances
              </span>

              <div className="border border-line rounded-[12px] overflow-x-auto">
                <table className="table-fixed w-full text-left border-collapse text-[12px]">
                  <thead>
                    <tr className="bg-raised/60 border-b border-line text-[11px] uppercase tracking-[0.06em] text-text-muted">
                      <th className="w-[36%] xl:w-[34%] p-[10px_12px] font-medium">Rule</th>
                      <th className="w-[26%] xl:w-[24%] p-[10px_12px] font-medium">Expected Value</th>
                      <th className="w-[20%] xl:w-[16%] p-[10px_12px] font-medium">Status</th>
                      <th className="w-[18%] xl:w-[16%] p-[10px_12px] font-medium">Source</th>
                      <th className="hidden xl:table-cell xl:w-[10%] p-[10px_12px] font-medium text-right">
                        Verified
                      </th>
                    </tr>
                  </thead>
                  <tbody>
                    {profileDetail.rules.map((rule) => {
                      const sourceLabel =
                        rule.source_type === 'official' ||
                        rule.source_type === 'official_ads' ||
                        rule.source_type === 'official_api'
                          ? S.summary.src.official
                          : rule.source_type === 'community'
                          ? S.summary.src.community
                          : S.summary.src.app;
                      return (
                        <tr
                          key={rule.id}
                          className="border-b border-line/50 hover:bg-raised/30 transition-colors"
                        >
                          <td className="min-w-0 p-[10px_12px] font-medium text-text break-words align-top">
                            <div>{rule.label}</div>
                            {rule.note && (
                              <div className="text-[11px] text-text-muted font-normal mt-0.5">
                                {rule.note}
                              </div>
                            )}
                          </td>
                          <td className="min-w-0 p-[10px_12px] font-mono text-text [overflow-wrap:anywhere] whitespace-pre-line align-top">
                            {rule.value_formatted}
                          </td>
                          <td className="min-w-0 p-[10px_12px] align-top">
                            <span
                              className={`inline-block whitespace-nowrap px-[6px] py-[2px] rounded text-[11px] font-medium ${
                                rule.status === 'required'
                                  ? 'bg-action/20 text-action'
                                  : 'bg-warn/20 text-warn'
                              }`}
                            >
                              {rule.status}
                            </span>
                          </td>
                          <td className="min-w-0 p-[10px_12px] text-text-muted break-words align-top">
                            <span>{sourceLabel}</span>
                            {rule.verified && (
                              <span
                                className="xl:hidden ml-1 font-mono text-[11px] text-pass"
                                title="Verified"
                              >
                                ✓
                              </span>
                            )}
                          </td>
                          <td className="hidden xl:table-cell p-[10px_12px] text-right align-top">
                            <span
                              className={`font-mono text-[11px] ${
                                rule.verified ? 'text-pass' : 'text-text-muted'
                              }`}
                            >
                              {rule.verified ? 'Yes' : 'No'}
                            </span>
                          </td>
                        </tr>
                      );
                    })}
                  </tbody>
                </table>
              </div>
            </div>
          </>
        )}
      </div>
    </div>
  );
};