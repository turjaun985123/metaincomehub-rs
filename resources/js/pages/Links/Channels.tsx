import { Head } from '@inertiajs/react';

import Layout from '../../components/Layout';
import { ChannelCard, EmptyNote, type ChannelItem } from './shared';

/** Source alllinks/channel_links.html. */
export default function Channels({ channel_links }: { channel_links: ChannelItem[] }) {
    return (
        <Layout>
            <Head title="Telegram Channels — MetaIncomeHub" />
            <div className="links-wrap">
                <div className="section" style={{ marginBottom: '2.5rem' }}>
                    <h2 className="section-title">
                        <i className="fas fa-link" /> Channels
                    </h2>
                    {channel_links.length ? (
                        channel_links.map((c) => <ChannelCard key={c.id} item={c} />)
                    ) : (
                        <EmptyNote text="No channels yet." />
                    )}
                </div>
            </div>
        </Layout>
    );
}
