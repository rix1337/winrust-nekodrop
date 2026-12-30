//! What the program says, in English, German, French, Spanish and Russian.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lang { En, De, Fr, Es, Ru }

impl Lang {
    /// From "de", "de-AT" or "de_AT". Anything without a translation is English.
    pub fn from_code(code: &str) -> Lang {
        match code.trim().to_ascii_lowercase().split(['-', '_']).next().unwrap_or("") {
            "de" => Lang::De,
            "fr" => Lang::Fr,
            "es" => Lang::Es,
            "ru" => Lang::Ru,
            _ => Lang::En,
        }
    }
}

/// key, English, German, French, Spanish, Russian. `{}` is filled in.
const TABLE: &[[&str; 6]] = &[
    ["Looking", "Looking for devices…", "Geräte werden gesucht…", "Recherche d'appareils…", "Buscando dispositivos…", "Поиск устройств…"],
    ["Missing", "NekoDrop is not installed", "NekoDrop ist nicht installiert", "NekoDrop n'est pas installé", "NekoDrop no está instalado", "NekoDrop не установлен"],
    ["MissingHow", "This panel shows the devices NekoDrop finds.", "Diese Leiste zeigt die Geräte, die NekoDrop findet.", "Ce panneau montre les appareils que NekoDrop trouve.", "Este panel muestra los dispositivos que encuentra NekoDrop.", "Эта панель показывает устройства, найденные NekoDrop."],
    ["MissingFix", "Get NekoDrop", "NekoDrop laden", "Obtenir NekoDrop", "Obtener NekoDrop", "Скачать NekoDrop"],
    ["NoBridge", "One part of NekoDrop is missing", "Ein Teil von NekoDrop fehlt", "Il manque une partie de NekoDrop", "Falta una parte de NekoDrop", "Не хватает части NekoDrop"],
    ["NoBridgeHow", "Run its setup again and tick “AI assistant (MCP)”. No AI is used here.", "Setup erneut starten und „AI assistant (MCP)“ ankreuzen. KI wird hier nicht benutzt.", "Relancez son installation et cochez « AI assistant (MCP) ». Aucune IA n'est utilisée ici.", "Ejecuta de nuevo su instalador y marca «AI assistant (MCP)». Aquí no se usa ninguna IA.", "Запустите установку ещё раз и отметьте «AI assistant (MCP)». ИИ здесь не используется."],
    ["NoBridgeFix", "Get the setup", "Setup laden", "Obtenir l'installateur", "Obtener el instalador", "Скачать установщик"],
    ["Closed", "NekoDrop is not running", "NekoDrop läuft nicht", "NekoDrop n'est pas lancé", "NekoDrop no está abierto", "NekoDrop не запущен"],
    ["ClosedHow", "Start it to see the devices around you.", "Starte es, um Geräte in der Nähe zu sehen.", "Lancez-le pour voir les appareils à proximité.", "Ábrelo para ver los dispositivos cercanos.", "Запустите его, чтобы увидеть устройства рядом."],
    ["ClosedFix", "Start NekoDrop", "NekoDrop starten", "Lancer NekoDrop", "Abrir NekoDrop", "Запустить NekoDrop"],
    ["Off", "NekoDrop does not answer", "NekoDrop antwortet nicht", "NekoDrop ne répond pas", "NekoDrop no responde", "NekoDrop не отвечает"],
    ["OffHow", "In NekoDrop, open the lightning bolt (AI assistant) and turn on MCP. If it is on, sign out of Windows and in again.", "In NekoDrop den Blitz (AI assistant) öffnen und MCP einschalten. Ist es an, bei Windows ab- und wieder anmelden.", "Dans NekoDrop, ouvrez l'éclair (AI assistant) et activez MCP. S'il est actif, fermez puis rouvrez la session Windows.", "En NekoDrop, abre el rayo (AI assistant) y activa MCP. Si ya lo está, cierra la sesión de Windows y vuelve a entrar.", "В NekoDrop откройте молнию (AI assistant) и включите MCP. Если он включён, выйдите из Windows и войдите снова."],
    ["OffFix", "Open NekoDrop", "NekoDrop öffnen", "Ouvrir NekoDrop", "Abrir NekoDrop", "Открыть NekoDrop"],
    ["ReadOnly", "One switch is still off", "Ein Schalter ist noch aus", "Il reste un réglage à activer", "Falta activar un ajuste", "Осталось включить один параметр"],
    ["ReadOnlyHow", "In NekoDrop, open the lightning bolt (AI assistant) and set Allow changes to Always.", "In NekoDrop den Blitz (AI assistant) öffnen und „Allow changes“ auf „Always“ stellen.", "Dans NekoDrop, ouvrez l'éclair (AI assistant) et réglez « Allow changes » sur « Always ».", "En NekoDrop, abre el rayo (AI assistant) y pon «Allow changes» en «Always».", "В NekoDrop откройте молнию (AI assistant) и выберите для «Allow changes» значение «Always»."],
    ["ReadOnlyFix", "Open NekoDrop", "NekoDrop öffnen", "Ouvrir NekoDrop", "Abrir NekoDrop", "Открыть NekoDrop"],
    ["Failed", "NekoDrop reports a problem", "NekoDrop meldet ein Problem", "NekoDrop signale un problème", "NekoDrop informa de un problema", "NekoDrop сообщает о проблеме"],
    ["FailedFix", "Open NekoDrop", "NekoDrop öffnen", "Ouvrir NekoDrop", "Abrir NekoDrop", "Открыть NekoDrop"],
    ["Nobody", "No devices nearby", "Keine Geräte in der Nähe", "Aucun appareil à proximité", "No hay dispositivos cerca", "Рядом нет устройств"],
    ["NobodyHow", "Open AirDrop, Quick Share or LocalSend on the other device.", "Öffne AirDrop, Quick Share oder LocalSend auf dem anderen Gerät.", "Ouvrez AirDrop, Quick Share ou LocalSend sur l'autre appareil.", "Abre AirDrop, Quick Share o LocalSend en el otro dispositivo.", "Откройте AirDrop, Quick Share или LocalSend на другом устройстве."],
    ["Hint", "Click a device or drop files on it", "Gerät anklicken oder Dateien darauf ziehen", "Cliquez sur un appareil ou déposez-y des fichiers", "Haz clic en un dispositivo o suelta archivos en él", "Нажмите на устройство или перетащите на него файлы"],
    ["HintClipboard", "Send the clipboard", "Zwischenablage senden", "Envoyer le presse-papiers", "Enviar el portapapeles", "Отправить буфер обмена"],
    ["HintCancel", "Cancel", "Abbrechen", "Annuler", "Cancelar", "Отменить"],
    ["HintApp", "Open NekoDrop", "NekoDrop öffnen", "Ouvrir NekoDrop", "Abrir NekoDrop", "Открыть NekoDrop"],
    ["HintClose", "Close", "Schließen", "Fermer", "Cerrar", "Закрыть"],
    ["StagedOne", "1 file: pick a device", "1 Datei: Gerät wählen", "1 fichier : choisissez un appareil", "1 archivo: elige un dispositivo", "1 файл: выберите устройство"],
    ["Staged", "{} files: pick a device", "{} Dateien: Gerät wählen", "{} fichiers : choisissez un appareil", "{} archivos: elige un dispositivo", "Файлов: {}. Выберите устройство"],
    ["Wants", "Wants to send you something", "Möchte dir etwas senden", "Veut vous envoyer quelque chose", "Quiere enviarte algo", "Хочет вам что-то отправить"],
    ["Accept", "Accept", "Annehmen", "Accepter", "Aceptar", "Принять"],
    ["Decline", "Decline", "Ablehnen", "Refuser", "Rechazar", "Отклонить"],
    ["Arrived", "{} has arrived", "{} ist angekommen", "{} est arrivé", "{} ha llegado", "Получено: {}"],
    ["Reveal", "Show in folder", "Im Ordner zeigen", "Voir le dossier", "Ver en carpeta", "Показать в папке"],
    ["RevealLink", "Open link", "Link öffnen", "Ouvrir le lien", "Abrir enlace", "Открыть ссылку"],
    ["Dismiss", "Close", "Schließen", "Fermer", "Cerrar", "Закрыть"],
    ["MenuSound", "Alert sound", "Hinweiston", "Son d'alerte", "Sonido de aviso", "Звук уведомления"],
    ["Sent", "Sending…", "Wird gesendet…", "Envoi en cours…", "Enviando…", "Отправка…"],
    ["TooMany", "Up to 16 files at once", "Höchstens 16 Dateien auf einmal", "16 fichiers à la fois au maximum", "Hasta 16 archivos a la vez", "Не более 16 файлов за раз"],
    ["Folder", "Zip the folder first, then send the ZIP", "Ordner erst als ZIP packen, dann senden", "Compressez d'abord le dossier en ZIP", "Comprime antes la carpeta en un ZIP", "Сначала упакуйте папку в ZIP"],
    ["Path", "Only files on a local drive can be sent", "Nur Dateien auf einem lokalen Laufwerk", "Seulement des fichiers d'un disque local", "Solo archivos de una unidad local", "Только файлы с локального диска"],
    ["Pick", "Files to send to {}", "Dateien für {}", "Fichiers à envoyer à {}", "Archivos para {}", "Файлы для {}"],
    ["Tip", "AirDrop: {} nearby", "AirDrop: {} in der Nähe", "AirDrop : {} à proximité", "AirDrop: {} cerca", "AirDrop: рядом {}"],
    ["TipAsk", "{} wants to send something", "{} möchte etwas senden", "{} veut envoyer quelque chose", "{} quiere enviar algo", "{} хочет что-то отправить"],
    ["MenuPanel", "Show devices", "Geräte zeigen", "Afficher les appareils", "Mostrar dispositivos", "Показать устройства"],
    ["MenuAuto", "Alert me when something arrives", "Melden, wenn etwas ankommt", "M'alerter à la réception", "Avisarme al recibir algo", "Уведомлять при получении"],
    ["MenuSingle", "Hide NekoDrop's own icon", "Eigenes Symbol von NekoDrop ausblenden", "Masquer l'icône de NekoDrop", "Ocultar el icono de NekoDrop", "Скрыть значок самого NekoDrop"],
    ["Startup", "Start with Windows", "Mit Windows starten", "Démarrer avec Windows", "Iniciar con Windows", "Запускать вместе с Windows"],
    ["Search", "Commands in WinRust search", "Befehle in der WinRust-Suche", "Commandes dans la recherche WinRust", "Comandos en la búsqueda de WinRust", "Команды в поиске WinRust"],
    ["About", "About NekoDrop Bar", "Über NekoDrop Bar", "À propos de NekoDrop Bar", "Acerca de NekoDrop Bar", "О программе NekoDrop Bar"],
    ["Exit", "Exit", "Beenden", "Quitter", "Salir", "Выход"],
    ["Welcome", "Start AirDrop with Windows?\n\nThe icon is now in the tray. Click it to see the devices nearby.", "AirDrop mit Windows starten?\n\nDas Symbol ist jetzt im Infobereich. Ein Klick zeigt die Geräte in der Nähe.", "Démarrer AirDrop avec Windows ?\n\nL'icône est maintenant dans la zone de notification. Cliquez dessus pour voir les appareils à proximité.", "¿Iniciar AirDrop con Windows?\n\nEl icono ya está en el área de notificación. Haz clic para ver los dispositivos cercanos.", "Запускать AirDrop вместе с Windows?\n\nЗначок уже в области уведомлений. Нажмите на него, чтобы увидеть устройства рядом."],
];

pub fn text(l: Lang, key: &str, arg: &str) -> String {
    TABLE.iter().find(|r| r[0] == key).map_or(key, |r| r[1 + l as usize]).replace("{}", arg)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_translation_is_there_and_takes_the_same_argument() {
        for r in TABLE {
            for t in &r[1..] {
                assert!(!t.is_empty(), "{}", r[0]);
                assert_eq!(t.matches("{}").count(), r[1].matches("{}").count(), "{}: {t}", r[0]);
            }
        }
        assert_eq!(text(Lang::from_code("de_AT"), "Staged", "3"), "3 Dateien: Gerät wählen");
        assert_eq!(Lang::from_code("ja"), Lang::En);
    }
}
