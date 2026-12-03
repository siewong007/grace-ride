import { useState } from 'react';
import { useLocation, useNavigate } from 'react-router-dom';
import { useTranslation } from 'react-i18next';
import { Button, Card, ErrorBox, Page, PageHeader, useAction } from '../components/ui';
import { passkeySupported, resetPasskey } from '../webauthn';

export default function ResetPasskey() {
  const { t } = useTranslation('auth');
  const { hash } = useLocation();
  const navigate = useNavigate();
  const { busy, error, run } = useAction();
  const [completed, setCompleted] = useState(false);
  const title = t('resetPasskey');

  return (
    <Page>
      <PageHeader title={title} />
      <Card className="stack">
        <ErrorBox error={error} />
        {completed ? (
          <>
            <p role="status">{t('resetPasskeyDone')}</p>
            <a href="/login">{t('login')}</a>
          </>
        ) : !hash ? (
          <p>{t('resetPasskeyInvalid')}</p>
        ) : !passkeySupported() ? (
          <p>{t('resetPasskeyBrowser')}</p>
        ) : (
          <Button loading={busy} onClick={() => run(async () => {
            await resetPasskey(hash.slice(1));
            setCompleted(true);
            navigate('/reset-passkey', { replace: true });
          })}>{title}</Button>
        )}
      </Card>
    </Page>
  );
}
