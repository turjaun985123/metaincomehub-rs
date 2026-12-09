import { Head } from '@inertiajs/react';

import Layout from '../../components/Layout';
import { ApkCard, EmptyNote, type ApkItem } from './shared';

/** Source alllinks/apk_links.html. */
export default function Apks({ apk_links }: { apk_links: ApkItem[] }) {
    return (
        <Layout>
            <Head title="APK Downloads — MetaIncomeHub" />
            <div className="links-wrap">
                <div className="section" style={{ marginBottom: '2.5rem' }}>
                    <h2 className="section-title">
                        <i className="fas fa-mobile-screen-button" /> APK Downloads
                    </h2>
                    {apk_links.length ? (
                        apk_links.map((a) => <ApkCard key={a.id} item={a} />)
                    ) : (
                        <EmptyNote text="No APK links yet." />
                    )}
                </div>
            </div>
        </Layout>
    );
}
