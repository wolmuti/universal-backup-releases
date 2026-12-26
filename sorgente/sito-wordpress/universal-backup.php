<?php
/**
 * Universal Backup su wolmuti.com, nello stile degli altri programmi.
 *
 * Si usa con Code Snippets ("Esegui ovunque") insieme allo snippet «wolmuti Software», che resta invariato.
 * Alla prima apertura della Bacheca, una volta sola:
 *   1. aggiunge la voce «universal-backup» alle impostazioni di Software wolmuti (le altre non si toccano);
 *   2. crea le pagine /it/universal-backup/ e /en/universal-backup-en/, collegate fra loro;
 *   3. aggiunge la scheda del programma nelle due home, dopo Universal Ping.
 * Poi serve solo per lo shortcode [universal_backup_iso lang="it|en"] (download della ISO di ripristino).
 * Le pubblicazioni successive si fanno da Bacheca > Software wolmuti > Impostazioni.
 */

if (!defined('ABSPATH')) {
	exit;
}

function wolmuti_ub_voce() {
	$v = '0.1.0-beta.3';
	return [
		'nome'     => 'Universal Backup',
		'nome_en'  => 'Universal Backup',
		'versione' => $v,
		'data'     => '2026-12-25',
		'repo'     => 'wolmuti/universal-backup-releases',
		'tag'      => 'v' . $v,
		'pagina'   => home_url('/it/universal-backup/'),
		'youtube_it' => '',
		'youtube_en' => '',
		'descrizione_it' => 'Backup gratuito per computer di casa e di lavoro: salva file e cartelle, partizioni, dischi interi o tutto il computer, in modo completo, incrementale o differenziale. Dai backup dei dischi recuperi anche un singolo file. I backup partono da soli ogni giorno o ogni tot ore o minuti, anche a finestra chiusa. Si possono cifrare e bloccare contro modifiche e cancellazioni, e ricevi l\'esito per email dal tuo server SMTP. Se il computer non si avvia più, lo ripristini con la ISO di disaster recovery. Su Mac si salvano file e cartelle, non i dischi interi. Si aggiorna con un clic. Portatile o installabile. In italiano e inglese.',
		'descrizione_en' => 'Free backup for home and work computers: save files and folders, partitions, whole disks or the entire computer, as full, incremental or differential backups. You can also recover a single file from a disk backup. Backups start on their own every day or every few hours or minutes, even with the window closed. They can be encrypted and locked against changes and deletion, and you get the result by email from your own SMTP server. If the computer no longer starts, restore it with the disaster recovery ISO. On a Mac it backs up files and folders, not whole disks. Updates with one click. Portable or installable. In Italian and English.',
		'file' => [
			['os' => 'windows', 'nome' => "UniversalBackup_{$v}_Windows_setup.exe", 'it' => 'Windows 10/11 (64 bit) – installer .exe', 'en' => 'Windows 10/11 (64-bit) – .exe installer'],
			['os' => 'windows', 'nome' => "UniversalBackup_{$v}_Windows_portable.zip", 'it' => 'Windows – portatile .zip, si avvia senza installare', 'en' => 'Windows – portable .zip, runs without installing'],
			['os' => 'macos', 'nome' => "UniversalBackup_{$v}_macOS.dmg", 'it' => 'macOS 11 o successivo (Apple Silicon e Intel) – .dmg', 'en' => 'macOS 11 or later (Apple Silicon and Intel) – .dmg'],
			['os' => 'macos', 'nome' => "UniversalBackup_{$v}_macOS.zip", 'it' => 'macOS – app in .zip', 'en' => 'macOS – app in .zip'],
			['os' => 'linux', 'nome' => "UniversalBackup_{$v}_Linux_amd64.deb", 'it' => 'Linux – .deb (Ubuntu, Debian, Mint)', 'en' => 'Linux – .deb (Ubuntu, Debian, Mint)'],
			['os' => 'linux', 'nome' => "UniversalBackup_{$v}_Linux_x86_64.rpm", 'it' => 'Linux – .rpm (Fedora, openSUSE)', 'en' => 'Linux – .rpm (Fedora, openSUSE)'],
			['os' => 'linux', 'nome' => "UniversalBackup_{$v}_Linux_portable.AppImage", 'it' => 'Linux – portatile AppImage (tutte le distribuzioni)', 'en' => 'Linux – portable AppImage (any distribution)'],
			['os' => 'aggiornamento', 'nome' => "UniversalBackup_{$v}_Windows_portable.exe", 'it' => 'Aggiornamento della versione portatile', 'en' => 'Portable version update'],
			['os' => 'aggiornamento', 'nome' => "UniversalBackup_{$v}_macOS.app.tar.gz", 'it' => 'Aggiornamento della versione per Mac', 'en' => 'Mac version update'],
			['os' => 'manuale', 'lingua' => 'it', 'nome' => "Manuale-Universal-Backup-{$v}-ITA.pdf", 'it' => 'Manuale d\'uso in italiano (PDF)', 'en' => 'User guide in Italian (PDF)'],
			['os' => 'manuale', 'lingua' => 'en', 'nome' => "User-Guide-Universal-Backup-{$v}-ENG.pdf", 'it' => 'Manuale d\'uso in inglese (PDF)', 'en' => 'User guide in English (PDF)'],
		],
		'aggiornamento' => [
			'windows-x86_64' => ['file' => "UniversalBackup_{$v}_Windows_setup.exe", 'sig' => 'dW50cnVzdGVkIGNvbW1lbnQ6IHNpZ25hdHVyZSBmcm9tIHRhdXJpIHNlY3JldCBrZXkKUlVTeXRCeGY3VnlxZFJpWEh0OTBPbmJRcjhhRHNxeDlRNzRROVdlSUd2ZWVFSHg3Q1JPc0lnU0JlaW9lSXFHeHdRYjBWWnM0bkdOZlhpcFBoWWNDU04xTGdCZ28xKzdDNUFJPQp0cnVzdGVkIGNvbW1lbnQ6IHRpbWVzdGFtcDoxNzk4MTg1NTQ4CWZpbGU6VW5pdmVyc2FsQmFja3VwXzAuMS4wLWJldGEuM19XaW5kb3dzX3NldHVwLmV4ZQpxamIwWTZwRGVhQlpnTkRUMmpFUG9QOE8yMVpIYkdCQXJXK2c3MkZRYllsZzM5aHEzMm5BMm92T2pUMFBNMFNnRkMrajhMeDIwZFZ1Z2Q3T2lpK3BEZz09Cg=='],
			'windows-portable-x86_64' => ['file' => "UniversalBackup_{$v}_Windows_portable.exe", 'sig' => 'dW50cnVzdGVkIGNvbW1lbnQ6IHNpZ25hdHVyZSBmcm9tIHRhdXJpIHNlY3JldCBrZXkKUlVTeXRCeGY3VnlxZFZvWjJXVjRIeGJlRSsxT1pvcVNuMHo3SGpGcGhDbE1rNHFTZWljT2U5WnFxdlloY0ZkU0pmSDBHT2N4ZWJhL3JJSHB6cDRrb3hjOU4zaUl2cVZ4eXdRPQp0cnVzdGVkIGNvbW1lbnQ6IHRpbWVzdGFtcDoxNzk4MTg1NTQ5CWZpbGU6VW5pdmVyc2FsQmFja3VwXzAuMS4wLWJldGEuM19XaW5kb3dzX3BvcnRhYmxlLmV4ZQo2RXQrNmUxUzNNcG02WGtQWVlBV1hLSGZnVDRoWmc2bmtkSitXQ1Z2S3J3Z3FHdS9KV3VuZGRvUHpMS1dWeXBtZEF6TFByUG5TTlpUTDJNanVnUTJEdz09Cg=='],
			'darwin-aarch64' => ['file' => "UniversalBackup_{$v}_macOS.app.tar.gz", 'sig' => 'dW50cnVzdGVkIGNvbW1lbnQ6IHNpZ25hdHVyZSBmcm9tIHRhdXJpIHNlY3JldCBrZXkKUlVTeXRCeGY3VnlxZFZ3bFp0WUhVTEZVUjlkNUlzVlZHcjgrcWxxVUExcFJqTWlVbHJQYlEybUw0WWdRWE5XWGlhZWdCVE83K2Jzc1R4S0ZxUVZQaDg0SzJzRUVNdlUyQXdjPQp0cnVzdGVkIGNvbW1lbnQ6IHRpbWVzdGFtcDoxNzk4MTk1NzIyCWZpbGU6VW5pdmVyc2FsQmFja3VwXzAuMS4wLWJldGEuM19tYWNPUy5hcHAudGFyLmd6ClFEZ3J1WFh5S3V6YnZHMGk3ZGs2djRaZHo1RWVqUi9ZM0R6bGVBenBhb0M4RzdrRWhmQ01lSzJCMVh4V1Q1TlY4SlRtZm9qdkRpQ2tudjdocUgyMUJnPT0K'],
			'darwin-x86_64' => ['file' => "UniversalBackup_{$v}_macOS.app.tar.gz", 'sig' => 'dW50cnVzdGVkIGNvbW1lbnQ6IHNpZ25hdHVyZSBmcm9tIHRhdXJpIHNlY3JldCBrZXkKUlVTeXRCeGY3VnlxZFZ3bFp0WUhVTEZVUjlkNUlzVlZHcjgrcWxxVUExcFJqTWlVbHJQYlEybUw0WWdRWE5XWGlhZWdCVE83K2Jzc1R4S0ZxUVZQaDg0SzJzRUVNdlUyQXdjPQp0cnVzdGVkIGNvbW1lbnQ6IHRpbWVzdGFtcDoxNzk4MTk1NzIyCWZpbGU6VW5pdmVyc2FsQmFja3VwXzAuMS4wLWJldGEuM19tYWNPUy5hcHAudGFyLmd6ClFEZ3J1WFh5S3V6YnZHMGk3ZGs2djRaZHo1RWVqUi9ZM0R6bGVBenBhb0M4RzdrRWhmQ01lSzJCMVh4V1Q1TlY4SlRtZm9qdkRpQ2tudjdocUgyMUJnPT0K'],
			'linux-x86_64' => ['file' => "UniversalBackup_{$v}_Linux_portable.AppImage", 'sig' => 'dW50cnVzdGVkIGNvbW1lbnQ6IHNpZ25hdHVyZSBmcm9tIHRhdXJpIHNlY3JldCBrZXkKUlVTeXRCeGY3VnlxZGZWTDdzSDVWYk93NlBlWkc1WnlUWVg3YlRKeStRL3EvQVJxSCtnQkJaU1AxdWFkWDBRTHFYQStSaGJjNlpNRElGQ1hQT2dIQmZ0YWRkQjRBK1ErRUFnPQp0cnVzdGVkIGNvbW1lbnQ6IHRpbWVzdGFtcDoxNzk4MTg1NTQ4CWZpbGU6VW5pdmVyc2FsQmFja3VwXzAuMS4wLWJldGEuM19MaW51eF9wb3J0YWJsZS5BcHBJbWFnZQprWWE4TXJLWUJCRkhDVU1UUEsyclc1Z3AxdkFjKzU5clQzcWdWVGJHQVV3SHNwd2YxODNoU3M2M1VCdFBDT0NJVk9PWkl4dHNGZS9GdVpncEczOC9DQT09Cg=='],
		],
		'iso' => ['nome' => "UniversalBackup_{$v}_DisasterRecovery.iso", 'ramo' => 'iso', 'byte' => 994011136, 'sha256' => [
			'29c57b8f780700dbc47edd44cdef30671fe273a6b7d59c31d056a25d6c095ccd',
			'338ff66f92c16d4793a8342f2824d5309c3604724556559e5a88a165ba599f55',
			'e07fcd7483c9fb5b82d479f2fa8c0dbcc4aa2f17e67e5c3a95d0b16063e075f1',
			'ad6912d0ba1aa57d1c0f9f52ec37005f8b3d2a127044c1be9c49b5eb96600126',
			'f7ada5dd0a75b7d52ebc5f4cb43d03794f8c2fd5aff0fb40a66027d6ee82081c',
			'24fb843b1ec5c39510f7030708fffb17cc455efb6ed97b375d3c36ad38b4b1cd',
			'9224171d830a605352b5501d1da4f31bcef9cef0eb1fbb03b927c9738da41e04',
			'4bf5408923be2f83458757e3904509a8b58691d6acdca100b2c32e75839e7159',
			'dd1c9e6826bc97c36d7e21395f6730187b8b25a9bf3c2f33286e699f24d99f2f',
			'fbb6248b13974f334604d27831a3a4da937350d47aada2411a61438c07e9b888',
			'3d1356ece199703bd63405a9f2b65495014d1e88df78a5665f4514c0f63d541a',
			'080a6f247702aaf65780c043f048ebc61f1fa61403af43a0914433f2e15a3eb9',
			]],
	];
}

/* ------------------------------------------------------------------ */
/* Pubblicazione, una volta sola                                       */
/* ------------------------------------------------------------------ */

add_action('admin_init', function () {
	if (get_option('wolmuti_ub_pubblicato') || wp_doing_ajax() || !current_user_can('manage_options')) {
		return;
	}
	if (!function_exists('wolmuti_sw_config')) {
		wolmuti_ub_avviso(['Manca lo snippet «wolmuti Software»: attivalo e ricarica la Bacheca.'], 'error');
		return;
	}
	// Un blocco di un minuto: due pagine della Bacheca aperte insieme non creano doppioni.
	if (!add_option('wolmuti_ub_blocco', time(), '', false)) {
		if ((int) get_option('wolmuti_ub_blocco') > time() - 60) {
			return;
		}
		update_option('wolmuti_ub_blocco', time(), false);
	}
	$fatto = [];

	$cfg = wolmuti_sw_config();
	if (empty($cfg['universal-backup'])) {
		$cfg['universal-backup'] = wolmuti_ub_voce();
		update_option('wolmuti_sw_config', $cfg);
		$fatto[] = 'Voce «universal-backup» aggiunta a Software wolmuti.';
	}

	$pagine = [];
	foreach (['it' => ['universal-backup', 'universal-ping'], 'en' => ['universal-backup-en', 'universal-ping-en']] as $lingua => [$slug, $modello]) {
		$p = get_page_by_path($slug);
		if (!$p) {
			$m = get_page_by_path($modello);
			$id = wp_insert_post([
				'post_type' => 'page', 'post_status' => 'publish', 'post_name' => $slug, 'post_title' => 'Universal Backup BETA',
				'comment_status' => 'closed', 'ping_status' => 'closed',
				'post_content' => wp_slash(wolmuti_ub_pagina($lingua)),
				'post_excerpt' => $lingua === 'it' ? 'Backup gratuito per Windows, Mac e Linux: file, dischi interi, disaster recovery.' : 'Free backup for Windows, Mac and Linux: files, whole disks, disaster recovery.',
			], true);
			if (is_wp_error($id)) {
				$fatto[] = 'Pagina ' . $slug . ' non creata: ' . $id->get_error_message();
				continue;
			}
			update_post_meta($id, '_wp_page_template', ($m ? get_post_meta($m->ID, '_wp_page_template', true) : '') ?: 'page-no-title');
			if (function_exists('pll_set_post_language')) {
				pll_set_post_language($id, $lingua);
			}
			$fatto[] = 'Pagina ' . get_permalink($id) . ' creata.';
		} else {
			$id = $p->ID;
		}
		$pagine[$lingua] = $id;
	}
	if (count($pagine) === 2 && function_exists('pll_save_post_translations')) {
		pll_save_post_translations($pagine);
	}

	foreach (['it' => 'home', 'en' => 'home-english'] as $lingua => $slug) {
		$home = get_page_by_path($slug);
		if (!$home || empty($pagine[$lingua]) || strpos($home->post_content, 'universal-backup') !== false) {
			continue;
		}
		$nuovo = wolmuti_ub_scheda($home->post_content, $lingua);
		if ($nuovo && !is_wp_error(wp_update_post(['ID' => $home->ID, 'post_content' => wp_slash($nuovo)], true))) {
			$fatto[] = 'Scheda aggiunta nella pagina ' . $slug . '.';
		} else {
			$fatto[] = 'Scheda NON aggiunta nella pagina ' . $slug . ': non ho trovato quella di Universal Ping da cui partire. La pagina non è stata toccata.';
		}
	}

	update_option('wolmuti_ub_pubblicato', '1');
	delete_option('wolmuti_ub_blocco');
	wolmuti_ub_avviso($fatto ?: ['Era già tutto a posto.'], 'success');
});

function wolmuti_ub_avviso($righe, $tipo) {
	add_action('admin_notices', function () use ($righe, $tipo) {
		echo '<div class="notice notice-' . esc_attr($tipo) . '"><p><strong>Universal Backup</strong></p><ul>';
		foreach ($righe as $r) {
			echo '<li>' . esc_html($r) . '</li>';
		}
		echo '</ul></div>';
	});
}

function wolmuti_ub_pagina($lingua) {
	return '<!-- wp:group {"align":"full","className":"wm-section","layout":{"type":"constrained","contentSize":"1000px"}} -->' . "\n"
		. '<div class="wp-block-group alignfull wm-section"><!-- wp:shortcode -->' . "\n"
		. '[wolmuti_download app="universal-backup" lang="' . $lingua . '"]' . "\n"
		. '<!-- /wp:shortcode -->' . "\n\n"
		. '<!-- wp:shortcode -->' . "\n"
		. '[universal_backup_iso lang="' . $lingua . '"]' . "\n"
		. '<!-- /wp:shortcode --></div>' . "\n"
		. '<!-- /wp:group -->';
}

/** Copia la scheda di Universal Ping, con i testi di Universal Backup, subito dopo l'originale. */
function wolmuti_ub_scheda($contenuto, $lingua) {
	$testi = $lingua === 'it'
		? ['Backup · Disaster recovery', 'Universal Backup BETA', 'Salva file, dischi o tutto il computer in automatico e recupera anche un solo file quando ti serve.']
		: ['Backup · Disaster recovery', 'Universal Backup BETA', 'Back up files, disks or the whole computer automatically, and recover even a single file when you need it.'];
	// Le schede sono gruppi «wm-card» senza altri gruppi dentro.
	if (!preg_match_all('~<!-- wp:group (?:(?!-->).)*wm-card(?:(?!-->).)*-->(?:(?!<!-- /?wp:group).)*<!-- /wp:group -->~s', $contenuto, $m, PREG_OFFSET_CAPTURE)) {
		return null;
	}
	foreach ($m[0] as [$scheda, $pos]) {
		if (!preg_match('~href="[^"]*/universal-ping(?:-en)?/?"~', $scheda)) {
			continue;
		}
		$n = 0;
		$copia = preg_replace('~/universal-ping(-en)?(?=/?")~', '/universal-backup$1', $scheda);
		$copia = preg_replace_callback('~(<p\b[^>]*>|<h3\b[^>]*>).*?(</p>|</h3>)~s', function ($x) use (&$n, $testi) {
			return isset($testi[$n]) ? $x[1] . $testi[$n++] . $x[2] : $x[0];
		}, $copia);
		if ($n !== 3) {
			return null;
		}
		$fine = $pos + strlen($scheda);
		return substr($contenuto, 0, $fine) . "\n\n" . $copia . substr($contenuto, $fine);
	}
	return null;
}

/* ------------------------------------------------------------------ */
/* Pagina download                                                     */
/* ------------------------------------------------------------------ */

// Finché non c'è la versione per Mac, la sua scheda lo dice invece di restare vuota.
add_filter('do_shortcode_tag', function ($html, $tag, $attr) {
	if ($tag !== 'wolmuti_download' || !is_array($attr) || ($attr['app'] ?? '') !== 'universal-backup') {
		return $html;
	}
	$testo = ($attr['lang'] ?? 'it') === 'en' ? 'Mac version coming soon.' : 'Versione per Mac in arrivo.';
	return preg_replace('~(<h3>macOS</h3>)\s*</div>~', '$1<p><small>' . $testo . '</small></p></div>', $html);
}, 10, 3);

/** La ISO supera i 100 MB ammessi per file nel repository: è divisa in parti, che il browser scarica, controlla e riunisce. */
add_shortcode('universal_backup_iso', function ($atts) {
	$a = shortcode_atts(['lang' => 'it'], $atts);
	$cfg = function_exists('wolmuti_sw_config') ? wolmuti_sw_config() : [];
	$c = $cfg['universal-backup'] ?? null;
	if (empty($c['iso']['sha256'])) {
		return '';
	}
	$en = $a['lang'] === 'en';
	$L = function ($it, $e) use ($en) {
		return $en ? $e : $it;
	};
	$dati = [
		'nome' => $c['iso']['nome'],
		'base' => 'https://raw.githubusercontent.com/' . $c['repo'] . '/' . $c['iso']['ramo'] . '/' . $c['tag'] . '/' . $c['iso']['nome'] . '.',
		'sha' => $c['iso']['sha256'],
		'byte' => $c['iso']['byte'],
		'corso' => $L('Scarico la ISO: %s. Lascia aperta questa pagina.', 'Downloading the ISO: %s. Keep this page open.'),
		'fine' => $L('ISO completa e verificata: la trovi tra i download.', 'ISO complete and verified: you will find it in your downloads.'),
		'errore' => $L('Download interrotto. Premi di nuovo il pulsante: riprende da dove era arrivato.', 'Download interrupted. Press the button again: it resumes from where it stopped.'),
	];
	ob_start();
	?>
	<div class="wolmuti-dl">
		<div class="wd-card" style="margin:16px 0">
			<h3><?php echo esc_html($L('ISO di disaster recovery', 'Disaster recovery ISO')); ?></h3>
			<p><?php echo esc_html($L(
				'Serve quando il computer non si avvia più: copiala su una chiavetta USB, avvia il computer da lì e ripristina il backup. Il file è grande circa 1 GB: scaricalo da un computer, non dal telefono.',
				'You need it when the computer no longer starts: copy it to a USB stick, start the computer from it and restore your backup. The file is about 1 GB: download it on a computer, not on a phone.'
			)); ?></p>
			<a class="wd-btn" role="button" href="#" id="ub-iso"><?php echo esc_html($L('Scarica la ISO (circa 1 GB)', 'Download the ISO (about 1 GB)')); ?></a>
			<p id="ub-iso-stato" role="status" aria-live="polite"></p>
		</div>
	</div>
	<script>
	(function () {
		var d = <?php echo wp_json_encode($dati, JSON_HEX_TAG | JSON_HEX_AMP); ?>, b = document.getElementById('ub-iso'), s = document.getElementById('ub-iso-stato');
		var parti = [], attivo = false;
		function esa(x) { return Array.from(new Uint8Array(x), function (n) { return n.toString(16).padStart(2, '0'); }).join(''); }
		async function parte(i, prima) {
			var r = await fetch(d.base + String(i + 1).padStart(3, '0'));
			if (!r.ok) throw new Error(r.status);
			var l = r.body.getReader(), pezzi = [], n = 0, x;
			while (!(x = await l.read()).done) {
				pezzi.push(x.value); n += x.value.length;
				var p = Math.floor((prima + n) * 100 / d.byte) + '%', t = d.corso.replace('%s', p);
				if (s.textContent !== t) s.textContent = t;
			}
			var blob = new Blob(pezzi);
			if (esa(await crypto.subtle.digest('SHA-256', await blob.arrayBuffer())) !== d.sha[i]) throw new Error('sha256');
			return blob;
		}
		b.addEventListener('click', async function (e) {
			e.preventDefault();
			if (attivo) return;
			attivo = true;
			s.textContent = d.corso.replace('%s', '0%');
			try {
				while (parti.length < d.sha.length) {
					parti.push(await parte(parti.length, parti.reduce(function (t, p) { return t + p.size; }, 0)));
				}
				var a = document.createElement('a');
				a.href = URL.createObjectURL(new Blob(parti, { type: 'application/octet-stream' }));
				a.download = d.nome;
				document.body.appendChild(a); a.click(); a.remove();
				s.textContent = d.fine;
			} catch (x) {
				s.textContent = d.errore;
			}
			attivo = false;
		});
	})();
	</script>
	<?php
	return ob_get_clean();
});
