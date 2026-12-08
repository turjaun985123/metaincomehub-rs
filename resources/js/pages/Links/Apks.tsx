import Layout from '../../components/Layout';
import { ApkCard, EmptyNote, type ApkItem } from './shared';

export default function Apks({ apk_links }: { apk_links: ApkItem[] }) {
    return (
        <Layout>
            <div className="mx-auto max-w-[860px] py-8">
                <h1 className="mb-5 font-display text-2xl font-extrabold">
                    APK <span style={{ color: 'var(--accent)' }}>Downloads</span>
                </h1>
                {apk_links.length ? (
                    <div className="grid gap-4 sm:grid-cols-2">
                        {apk_links.map((a) => (
                            <ApkCard key={a.id} item={a} />
                        ))}
                    </div>
                ) : (
                    <EmptyNote text="No APK links yet." />
                )}
            </div>
        </Layout>
    );
}
