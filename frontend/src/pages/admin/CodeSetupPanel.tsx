import { FormEvent, useEffect, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { Lock, Plus, SlidersHorizontal, Trash2 } from 'lucide-react';
import { del, post, put, useApi } from '../../api';
import { useAuth } from '../../auth';
import {
  Button,
  Card,
  CardSkeleton,
  EmptyState,
  ErrorBox,
  Field,
  Modal,
  Notice,
  Pill,
  useAction,
  useConfirm,
  useToast,
} from '../../components/ui';

export interface CodeGroup {
  group_key: string;
  name_en: string;
  name_zh: string;
  name_ms: string;
  description_en: string;
  description_zh: string;
  is_system: boolean;
  allow_custom: boolean;
  allow_deactivate: boolean;
}

export interface CodeItem {
  group_key: string;
  code: string;
  label_en: string;
  label_zh: string;
  label_ms: string;
  description_en: string;
  description_zh: string;
  icon: string;
  color_token: string;
  sort_order: number;
  is_default: boolean;
  is_active: boolean;
  is_system: boolean;
  updated_at: string;
}

export interface AdminCodesResponse {
  etag: string;
  groups: CodeGroup[];
  items: Record<string, CodeItem[]>;
}

export interface FeatureFlagItem {
  flag_key: string;
  enabled: boolean;
  label_en: string;
  label_zh: string;
  description_en: string;
  description_zh: string;
  rollout_group_ids: number[];
  updated_at: string;
}

export interface FeatureFlagsResponse {
  flags: FeatureFlagItem[];
}

export default function CodeSetupPanel() {
  const { t, i18n } = useTranslation('admin');
  const { can } = useAuth();
  const canEditCodes = can('admin_settings', 'update');
  const isZh = i18n.language.startsWith('zh');
  const toast = useToast();
  const confirm = useConfirm();
  const { busy, error: actionError, run } = useAction();

  const codesRes = useApi<AdminCodesResponse>('/admin/codes');
  const flagsRes = useApi<FeatureFlagsResponse>('/admin/settings/features');
  const groupsRes = useApi<{ id: number; name: string; is_all?: boolean }[]>('/groups');

  const groups = codesRes.data?.groups ?? [];
  const [selectedGroupKey, setSelectedGroupKey] = useState<string>('');
  const activeGroupKey =
    groups.find((g) => g.group_key === selectedGroupKey)?.group_key ?? groups[0]?.group_key ?? '';
  const activeGroup = groups.find((g) => g.group_key === activeGroupKey);
  const groupItems = (activeGroupKey && codesRes.data?.items?.[activeGroupKey]) || [];

  const [editing, setEditing] = useState<CodeItem | null>(null);
  const [adding, setAdding] = useState(false);

  const [codeInput, setCodeInput] = useState('');
  const [labelEn, setLabelEn] = useState('');
  const [labelZh, setLabelZh] = useState('');
  const [labelMs, setLabelMs] = useState('');
  const [descEn, setDescEn] = useState('');
  const [descZh, setDescZh] = useState('');
  const [iconInput, setIconInput] = useState('');
  const [colorToken, setColorToken] = useState('');
  const [sortOrder, setSortOrder] = useState('50');
  const [isDefault, setIsDefault] = useState(false);
  const [isActive, setIsActive] = useState(true);
  const [rolloutFlag, setRolloutFlag] = useState<FeatureFlagItem | null>(null);
  const [rolloutGroupIds, setRolloutGroupIds] = useState<number[]>([]);

  useEffect(() => {
    const onCodes = () => {
      codesRes.reload();
      flagsRes.reload();
    };
    window.addEventListener('gr:codes', onCodes);
    return () => window.removeEventListener('gr:codes', onCodes);
  }, [codesRes, flagsRes]);

  const openAdd = () => {
    setCodeInput('');
    setLabelEn('');
    setLabelZh('');
    setLabelMs('');
    setDescEn('');
    setDescZh('');
    setIconInput('');
    setColorToken('');
    setSortOrder('50');
    setIsDefault(false);
    setIsActive(true);
    setAdding(true);
  };

  const openEdit = (item: CodeItem) => {
    setCodeInput(item.code);
    setLabelEn(item.label_en);
    setLabelZh(item.label_zh);
    setLabelMs(item.label_ms);
    setDescEn(item.description_en || '');
    setDescZh(item.description_zh || '');
    setIconInput(item.icon || '');
    setColorToken(item.color_token || '');
    setSortOrder(String(item.sort_order));
    setIsDefault(item.is_default);
    setIsActive(item.is_active);
    setEditing(item);
  };

  const handleSaveItem = (e: FormEvent) => {
    e.preventDefault();
    if (!activeGroup) return;
    const orderNum = Number.parseInt(sortOrder, 10);
    const parsedOrder = Number.isFinite(orderNum) ? orderNum : 50;
    const optionalFields: Record<string, string> = {};
    if (descEn.trim()) optionalFields.description_en = descEn.trim();
    if (descZh.trim()) optionalFields.description_zh = descZh.trim();
    if (iconInput.trim()) optionalFields.icon = iconInput.trim();
    if (colorToken.trim()) optionalFields.color_token = colorToken.trim();

    if (adding) {
      run(async () => {
        await post(`/admin/codes/${encodeURIComponent(activeGroup.group_key)}/items`, {
          code: codeInput.trim().toLowerCase(),
          label_en: labelEn.trim(),
          label_zh: labelZh.trim(),
          label_ms: labelMs.trim(),
          sort_order: parsedOrder,
          is_default: isDefault,
          is_active: isActive,
          ...optionalFields,
        });
        setAdding(false);
        toast(t('settings.codeSaved'));
        codesRes.reload();
      });
    } else if (editing) {
      run(async () => {
        await put(
          `/admin/codes/${encodeURIComponent(activeGroup.group_key)}/items/${encodeURIComponent(editing.code)}`,
          {
            label_en: labelEn.trim(),
            label_zh: labelZh.trim(),
            label_ms: labelMs.trim(),
            sort_order: parsedOrder,
            is_default: isDefault,
            is_active: isActive,
            ...optionalFields,
          },
        );
        setEditing(null);
        toast(t('settings.codeSaved'));
        codesRes.reload();
      });
    }
  };

  const handleToggleActive = (item: CodeItem) => {
    if (!activeGroup || item.is_system || !activeGroup.allow_deactivate) return;
    run(async () => {
      await put(
        `/admin/codes/${encodeURIComponent(item.group_key)}/items/${encodeURIComponent(item.code)}`,
        {
          label_en: item.label_en,
          label_zh: item.label_zh,
          label_ms: item.label_ms,
          sort_order: item.sort_order,
          is_default: item.is_default,
          is_active: !item.is_active,
        },
      );
      toast(t('settings.codeSaved'));
      codesRes.reload();
    });
  };

  const handleDelete = async (item: CodeItem) => {
    if (!activeGroup || item.is_system || !activeGroup.allow_custom) return;
    const ok = await confirm({
      title: t('settings.deleteCodeTitle', { code: item.code }),
      body: t('settings.deleteCodeBody'),
      confirmLabel: t('settings.delete'),
      tone: 'danger',
    });
    if (!ok) return;
    run(async () => {
      await del(
        `/admin/codes/${encodeURIComponent(item.group_key)}/items/${encodeURIComponent(item.code)}`,
      );
      toast(t('settings.codeDeleted'));
      codesRes.reload();
    });
  };

  const handleToggleFeature = (flag: FeatureFlagItem) => {
    run(async () => {
      await put(`/admin/settings/features/${encodeURIComponent(flag.flag_key)}`, {
        enabled: !flag.enabled,
      });
      toast(t('settings.saved'));
      flagsRes.reload();
    });
  };

  if (codesRes.loading && !codesRes.data) {
    return <CardSkeleton />;
  }

  return (
    <div className="stack gap-lg">
      <Card>
        <div className="row between wrap gap-sm">
          <div>
            <h3>{t('settings.codesTitle')}</h3>
            <p className="muted small">{t('settings.codesDesc')}</p>
          </div>
          {canEditCodes && activeGroup?.allow_custom && (
            <Button type="button" size="sm" onClick={openAdd} disabled={busy}>
              <Plus size={15} /> {t('settings.addCode')}
            </Button>
          )}
        </div>
        <ErrorBox error={actionError ?? codesRes.error} />
        {groups.length === 0 ? (
          <EmptyState icon={<SlidersHorizontal size={24} />} title={t('settings.noCodes')} />
        ) : (
          <div className="stack gap-md">
            <div className="row wrap gap-xs" role="tablist" aria-label={t('settings.codesTitle')}>
              {groups.map((g) => {
                const selected = g.group_key === activeGroupKey;
                return (
                  <button
                    key={g.group_key}
                    type="button"
                    role="tab"
                    aria-selected={selected}
                    className={`chip ${selected ? 'active' : ''}`}
                    onClick={() => setSelectedGroupKey(g.group_key)}
                  >
                    {g.is_system && <Lock size={12} aria-hidden="true" />}
                    <span>{isZh ? g.name_zh : g.name_en}</span>
                  </button>
                );
              })}
            </div>

            {activeGroup && (
              <Notice tone={activeGroup.is_system ? 'warning' : 'info'}>
                <div className="row between wrap gap-sm">
                  <div>
                    <strong>{isZh ? activeGroup.name_zh : activeGroup.name_en}</strong>{' '}
                    <span className="muted small">({activeGroup.group_key})</span>
                    <div className="small muted">
                      {isZh ? activeGroup.description_zh : activeGroup.description_en}
                    </div>
                  </div>
                  <Pill tone={activeGroup.is_system ? 'neutral' : 'info'}>
                    {activeGroup.is_system ? t('settings.systemLocked') : t('settings.adminEditable')}
                  </Pill>
                </div>
              </Notice>
            )}

            <div className="stack gap-xs">
              {groupItems.map((item) => (
                <div
                  key={item.code}
                  className="card flat row between wrap gap-sm"
                  style={{ padding: '0.75rem 1rem' }}
                >
                  <div className="stack gap-xs">
                    <div className="row wrap gap-xs" style={{ alignItems: 'center' }}>
                      <code>{item.code}</code>
                      <strong>{isZh ? item.label_zh : item.label_en}</strong>
                      <span className="muted small">
                        ({isZh ? item.label_en : item.label_zh}
                        {item.label_ms ? ` · ${item.label_ms}` : ''})
                      </span>
                      {item.is_default && <Pill tone="info">{t('settings.defaultBadge')}</Pill>}
                      {!item.is_active && <Pill tone="warning">{t('settings.inactive')}</Pill>}
                    </div>
                  </div>

                  {canEditCodes && (
                    <div className="row gap-xs">
                      <Button
                        type="button"
                        size="sm"
                        variant="secondary"
                        onClick={() => openEdit(item)}
                        disabled={busy}
                      >
                        {t('settings.edit')}
                      </Button>
                      {activeGroup && !item.is_system && activeGroup.allow_deactivate && (
                        <Button
                          type="button"
                          size="sm"
                          variant="secondary"
                          onClick={() => handleToggleActive(item)}
                          disabled={busy}
                        >
                          {item.is_active ? t('settings.deactivate') : t('settings.activate')}
                        </Button>
                      )}
                      {activeGroup && !item.is_system && activeGroup.allow_custom && (
                        <Button
                          type="button"
                          size="sm"
                          variant="ghost"
                          aria-label={t('settings.deleteCodeTitle', { code: item.code })}
                          onClick={() => handleDelete(item)}
                          disabled={busy}
                        >
                          <Trash2 size={14} />
                        </Button>
                      )}
                    </div>
                  )}
                </div>
              ))}
            </div>
          </div>
        )}
      </Card>

      <Card>
        <div className="stack gap-xs" style={{ marginBottom: '0.75rem' }}>
          <h3>{t('settings.featuresTitle')}</h3>
          <p className="muted small">{t('settings.featuresDesc')}</p>
        </div>
        <ErrorBox error={flagsRes.error} />
        <div className="stack gap-xs">
          {(flagsRes.data?.flags ?? []).map((flag) => (
            <div
              key={flag.flag_key}
              className="card flat row between wrap gap-sm"
              style={{ padding: '0.75rem 1rem' }}
            >
              <div>
                <div className="row wrap gap-xs" style={{ alignItems: 'center' }}>
                  <strong>{isZh ? flag.label_zh : flag.label_en}</strong>
                  <code className="small muted">{flag.flag_key}</code>
                  {flag.rollout_group_ids.length > 0 && (
                    <Pill tone="info">
                      {t('settings.rolloutGroupsCount', { count: flag.rollout_group_ids.length })}
                    </Pill>
                  )}
                </div>
                <div className="small muted">
                  {isZh ? flag.description_zh : flag.description_en}
                </div>
              </div>
              <div className="row gap-xs">
                {canEditCodes && (groupsRes.data?.length ?? 0) > 0 && (
                  <Button
                    type="button"
                    size="sm"
                    variant="secondary"
                    onClick={() => {
                      setRolloutFlag(flag);
                      setRolloutGroupIds(flag.rollout_group_ids);
                    }}
                    disabled={busy}
                  >
                    {t('settings.rolloutGroupsBtn')}
                  </Button>
                )}
                <Button
                  type="button"
                  size="sm"
                  variant={flag.enabled ? 'primary' : 'secondary'}
                  onClick={() => handleToggleFeature(flag)}
                  disabled={busy || !canEditCodes}
                  aria-pressed={flag.enabled}
                >
                  {flag.enabled ? t('settings.featureOn') : t('settings.featureOff')}
                </Button>
              </div>
            </div>
          ))}
        </div>
      </Card>

      {(adding || editing) && activeGroup && (
        <Modal
          title={
            adding
              ? t('settings.addCodeTitle', { group: isZh ? activeGroup.name_zh : activeGroup.name_en })
              : t('settings.editCodeTitle', { code: editing?.code ?? '' })
          }
          onClose={() => {
            setAdding(false);
            setEditing(null);
          }}
        >
          <form className="stack gap-md" onSubmit={handleSaveItem}>
            {adding && (
              <Field label={t('settings.codeSlug')} hint={t('settings.codeSlugHint')}>
                <input
                  value={codeInput}
                  onChange={(e) => setCodeInput(e.target.value)}
                  placeholder="e.g. fellowship"
                  pattern="^[a-z0-9][a-z0-9_-]{0,47}$"
                  required
                />
              </Field>
            )}
            <Field label={t('settings.labelEn')}>
              <input value={labelEn} onChange={(e) => setLabelEn(e.target.value)} required />
            </Field>
            <Field label={t('settings.labelZh')}>
              <input value={labelZh} onChange={(e) => setLabelZh(e.target.value)} required />
            </Field>
            <Field label={t('settings.labelMs')}>
              <input value={labelMs} onChange={(e) => setLabelMs(e.target.value)} />
            </Field>
            <Field label={t('settings.descriptionEn')}>
              <input value={descEn} onChange={(e) => setDescEn(e.target.value)} />
            </Field>
            <Field label={t('settings.descriptionZh')}>
              <input value={descZh} onChange={(e) => setDescZh(e.target.value)} />
            </Field>
            <div className="form-grid two">
              <Field label={t('settings.iconToken')}>
                <input value={iconInput} onChange={(e) => setIconInput(e.target.value)} placeholder="e.g. car" />
              </Field>
              <Field label={t('settings.colorToken')}>
                <input value={colorToken} onChange={(e) => setColorToken(e.target.value)} placeholder="e.g. teal" />
              </Field>
            </div>
            <Field label={t('settings.sortOrder')}>
              <input
                type="number"
                value={sortOrder}
                onChange={(e) => setSortOrder(e.target.value)}
                required
              />
            </Field>
            <label className="check">
              <input
                type="checkbox"
                checked={isDefault}
                onChange={(e) => setIsDefault(e.target.checked)}
              />
              <span>{t('settings.isDefault')}</span>
            </label>
            {!(editing?.is_system) && activeGroup.allow_deactivate && (
              <label className="check">
                <input
                  type="checkbox"
                  checked={isActive}
                  onChange={(e) => setIsActive(e.target.checked)}
                />
                <span>{t('settings.isActive')}</span>
              </label>
            )}
            <div className="row end gap-sm">
              <Button
                type="button"
                variant="secondary"
                onClick={() => {
                  setAdding(false);
                  setEditing(null);
                }}
              >
                {t('settings.cancel', { defaultValue: 'Cancel' })}
              </Button>
              <Button type="submit" disabled={busy}>
                {t('settings.save')}
              </Button>
            </div>
          </form>
        </Modal>
      )}

      {rolloutFlag && (
        <Modal
          title={t('settings.rolloutTitle', { flag: isZh ? rolloutFlag.label_zh : rolloutFlag.label_en })}
          onClose={() => setRolloutFlag(null)}
        >
          <div className="stack gap-md">
            <p className="muted small">{t('settings.rolloutDesc')}</p>
            <div className="stack gap-xs">
              {(groupsRes.data ?? []).map((g) => {
                const checked = rolloutGroupIds.includes(g.id);
                return (
                  <label key={g.id} className="check">
                    <input
                      type="checkbox"
                      checked={checked}
                      onChange={() =>
                        setRolloutGroupIds((cur) =>
                          checked ? cur.filter((id) => id !== g.id) : [...cur, g.id],
                        )
                      }
                    />
                    <span>{g.name}</span>
                  </label>
                );
              })}
            </div>
            <div className="row end gap-sm">
              <Button type="button" variant="secondary" onClick={() => setRolloutFlag(null)}>
                {t('settings.cancel', { defaultValue: 'Cancel' })}
              </Button>
              <Button
                type="button"
                disabled={busy}
                onClick={() => {
                  run(async () => {
                    await put(`/admin/settings/features/${encodeURIComponent(rolloutFlag.flag_key)}`, {
                      enabled: rolloutFlag.enabled,
                      rollout_group_ids: rolloutGroupIds,
                    });
                    setRolloutFlag(null);
                    toast(t('settings.saved'));
                    flagsRes.reload();
                  });
                }}
              >
                {t('settings.save')}
              </Button>
            </div>
          </div>
        </Modal>
      )}
    </div>
  );
}
