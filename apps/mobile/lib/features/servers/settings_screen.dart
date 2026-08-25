import 'package:flutter/material.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../../core/providers/live_sync.dart';
import '../../core/providers/providers.dart';
import '../../l10n/l10n.dart';

/// Server management screen: active server info, advertised capabilities
/// and logout (revokes the locally stored token from secure storage).
class SettingsScreen extends ConsumerWidget {
  const SettingsScreen({super.key});

  Future<void> _confirmLogout(BuildContext context, WidgetRef ref) async {
    final l10n = context.l10n;
    final auth = ref.read(authStateProvider);
    final confirmed = await showDialog<bool>(
      context: context,
      builder: (dialogContext) => AlertDialog(
        title: Text(l10n.logoutConfirmTitle),
        content: Text(l10n.logoutConfirmBody),
        actions: [
          TextButton(
            onPressed: () => Navigator.of(dialogContext).pop(false),
            child: Text(l10n.cancelLabel),
          ),
          FilledButton(
            style: FilledButton.styleFrom(
              backgroundColor: Theme.of(dialogContext).colorScheme.error,
            ),
            onPressed: () => Navigator.of(dialogContext).pop(true),
            child: Text(l10n.confirmLabel),
          ),
        ],
      ),
    );
    if (confirmed ?? false) {
      // Tear down the live event stream before credentials vanish.
      await ref.read(connectionControllerProvider.notifier).stop();
      await auth.logout();
      // Router refreshListenable reacts to the AuthState change and lands
      // on /pairing automatically.
      if (context.mounted) {
        ScaffoldMessenger.of(context)
            .showSnackBar(SnackBar(content: Text(l10n.logoutDone)));
      }
    }
  }

  void _showAboutDialog(BuildContext context) {
    final l10n = context.l10n;
    showAboutDialog(
      context: context,
      applicationName: l10n.appName,
      applicationIcon: const Icon(Icons.inventory_2_outlined, size: 40),
      applicationLegalese: l10n.copyrightPyCentric,
      children: [Text(l10n.builtByPyCentric)],
    );
  }

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final l10n = context.l10n;
    final auth = ref.watch(authStateProvider);
    final versionAsync = ref.watch(serverVersionProvider);

    return Scaffold(
      appBar: AppBar(title: Text(l10n.settingsTitle)),
      body: ListView(
        padding: const EdgeInsets.all(16),
        children: [
          _SectionCard(
            header: l10n.activeServerHeader,
            icon: Icons.dns_outlined,
            children: [
              SelectableText(
                auth.serverUrl ?? l10n.serverNotConfigured,
                style: Theme.of(context).textTheme.bodyLarge,
              ),
            ],
          ),
          const SizedBox(height: 16),
          versionAsync.when(
            loading: () => const Center(child: CircularProgressIndicator()),
            error: (error, _) => Card(
              margin: EdgeInsets.zero,
              color: Theme.of(context).colorScheme.errorContainer,
              child: Padding(
                padding: const EdgeInsets.all(16),
                child: Text('$error',
                    style: TextStyle(
                        color:
                            Theme.of(context).colorScheme.onErrorContainer)),
              ),
            ),
            data: (version) => Column(
              children: [
                _SectionCard(
                  header: l10n.connectionDetailsHeader,
                  icon: Icons.settings_ethernet_outlined,
                  children: [
                    _KeyValueRow(
                        label: l10n.versionLabel, value: version.version),
                    _KeyValueRow(
                        label: l10n.apiVersionLabel,
                        value: version.apiVersion),
                  ],
                ),
                const SizedBox(height: 16),
                _SectionCard(
                  header: l10n.capabilitiesHeader,
                  icon: Icons.verified_user_outlined,
                  children: [
                    Wrap(
                      spacing: 8,
                      runSpacing: 8,
                      children: version.capabilities.isEmpty
                          ? [Chip(label: Text(l10n.capabilityActionsOff))]
                          : version.capabilities
                              .map((c) => Chip(
                                    avatar: c == 'actions'
                                        ? const Icon(Icons.bolt, size: 18)
                                        : null,
                                    label: Text(c),
                                  ))
                              .toList(),
                    ),
                  ],
                ),
              ],
            ),
          ),
          const SizedBox(height: 24),
          FilledButton.tonalIcon(
            style: FilledButton.styleFrom(minimumSize: const Size.fromHeight(48)),
            onPressed: () => _confirmLogout(context, ref),
            icon: const Icon(Icons.logout),
            label: Text(l10n.logoutButton),
          ),
          const SizedBox(height: 24),
          // PyCentric branding footer; opens the About dialog.
          Card(
            margin: EdgeInsets.zero,
            child: ListTile(
              key: const ValueKey('about-attribution-tile'),
              leading: const Icon(Icons.info_outline),
              title: Text(l10n.builtByPyCentric),
              subtitle: Text(l10n.copyrightPyCentric),
              trailing: const Icon(Icons.chevron_right),
              onTap: () => _showAboutDialog(context),
            ),
          ),
        ],
      ),
    );
  }
}

class _SectionCard extends StatelessWidget {
  const _SectionCard({
    required this.header,
    required this.icon,
    required this.children,
  });

  final String header;
  final IconData icon;
  final List<Widget> children;

  @override
  Widget build(BuildContext context) {
    final colorScheme = Theme.of(context).colorScheme;
    return Card(
      margin: EdgeInsets.zero,
      child: Padding(
        padding: const EdgeInsets.all(16),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Row(
              children: [
                Icon(icon, size: 20, color: colorScheme.primary),
                const SizedBox(width: 8),
                Expanded(
                  child: Text(header,
                      style: Theme.of(context).textTheme.titleSmall),
                ),
              ],
            ),
            const SizedBox(height: 12),
            ...children,
          ],
        ),
      ),
    );
  }
}

class _KeyValueRow extends StatelessWidget {
  const _KeyValueRow({required this.label, required this.value});

  final String label;
  final String value;

  @override
  Widget build(BuildContext context) {
    return Padding(
      padding: const EdgeInsets.symmetric(vertical: 4),
      child: Row(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          SizedBox(
            width: 110,
            child: Text('$label:',
                style: Theme.of(context).textTheme.bodySmall),
          ),
          Expanded(
            child: SelectableText(value,
                style: Theme.of(context).textTheme.bodyMedium),
          ),
        ],
      ),
    );
  }
}
