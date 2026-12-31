//! Generates the TypeScript types of the commands, and fails when the committed
//! file is out of date. To write it: `UPDATE_BINDINGS=1 cargo test -p dbee-desktop`.

use dbee_ai::{AiModel, ChatEnd, SharedRows};
use dbee_core::{
    AiProvider, ChangeSet, ChangeState, ChangeWarning, ChartKind, ChartTheme, Column, ColumnInfo,
    Condition, ConnectionParams, CsvImport, DescriptionChange, Destructive, DestructiveStatement,
    Error, ExportFormat, ExportSource, Field, Filter, ForeignKey, IndexInfo, MatchMode, Metadata,
    MetadataColumn, MetadataFunction, MetadataTable, PageRequest, PlannedStatement, Proposal,
    ReferencingKey, ResultView, RowChange, Sort, SshParams, TableKind, TableQuery, TableRef,
    TableStructure, TableSummary, TlsMode, TransactionState, Usage, Value, ViewColumn,
};
use dbee_core::{DiagramColumn, DiagramRelation, DiagramTable, SchemaDiagram};
use dbee_docker::{Detection, Engine};
use dbee_redis::{
    CommandReply, Content, HashEntry, KeyEntry, KeyKind, KeyPage, NewValue, Reply, ScoredMember,
    StreamEntry, Ttl, ValueEdit, ValuePage,
};
use dbee_storage::{
    AiChoice, AnswerEnd, AnswerPart, Change, Connection, ConnectionDraft, ConnectionId,
    Conversation, Environment, EnvironmentColor, HistoryEntry, Message, MessageContent,
    NodePosition, SavedQuery,
};
use ts_rs::{Config, TS};

use crate::{
    ai::{AiEvent, AiSettings},
    analysis::RowsDecision,
    changes::{Applied, Approval},
    commands::{SavedSecrets, SecretInput},
    docker::{CreationStage, ImageStatus, PasswordInput},
    local::{ContainerStatus, DockerEntry, FileEntry, LocalDatabases},
    removal::{RemovalItem, RemovalKind, RemovalPlan, RemovalReport},
    sql::{ResultEvent, ScriptEvent},
    updater::{DownloadProgress, UpdateStatus},
};

const PATH: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../src/ipc/bindings.ts");

fn generate() -> String {
    // They travel as JSON numbers.
    let config = Config::new().with_large_int("number");
    let declarations = [
        TlsMode::decl(&config),
        SshParams::decl(&config),
        ConnectionParams::decl(&config),
        EnvironmentColor::decl(&config),
        Environment::decl(&config),
        ConnectionId::decl(&config),
        ConnectionDraft::decl(&config),
        Connection::decl(&config),
        SecretInput::decl(&config),
        SavedSecrets::decl(&config),
        PageRequest::decl(&config),
        HistoryEntry::decl(&config),
        SavedQuery::decl(&config),
        Error::decl(&config),
        Value::decl(&config),
        Column::decl(&config),
        TableRef::decl(&config),
        TableKind::decl(&config),
        TableSummary::decl(&config),
        ColumnInfo::decl(&config),
        IndexInfo::decl(&config),
        ForeignKey::decl(&config),
        ReferencingKey::decl(&config),
        TableStructure::decl(&config),
        DiagramColumn::decl(&config),
        DiagramTable::decl(&config),
        DiagramRelation::decl(&config),
        SchemaDiagram::decl(&config),
        NodePosition::decl(&config),
        Condition::decl(&config),
        Filter::decl(&config),
        Sort::decl(&config),
        MatchMode::decl(&config),
        TableQuery::decl(&config),
        Field::decl(&config),
        RowChange::decl(&config),
        ChangeSet::decl(&config),
        PlannedStatement::decl(&config),
        DescriptionChange::decl(&config),
        ExportFormat::decl(&config),
        ExportSource::decl(&config),
        CsvImport::decl(&config),
        MetadataColumn::decl(&config),
        MetadataTable::decl(&config),
        MetadataFunction::decl(&config),
        Metadata::decl(&config),
        Destructive::decl(&config),
        DestructiveStatement::decl(&config),
        TransactionState::decl(&config),
        ResultEvent::decl(&config),
        ScriptEvent::decl(&config),
        KeyKind::decl(&config),
        KeyEntry::decl(&config),
        KeyPage::decl(&config),
        HashEntry::decl(&config),
        ScoredMember::decl(&config),
        StreamEntry::decl(&config),
        Content::decl(&config),
        ValuePage::decl(&config),
        NewValue::decl(&config),
        ValueEdit::decl(&config),
        Ttl::decl(&config),
        Reply::decl(&config),
        CommandReply::decl(&config),
        Detection::decl(&config),
        Engine::decl(&config),
        ImageStatus::decl(&config),
        PasswordInput::decl(&config),
        CreationStage::decl(&config),
        ContainerStatus::decl(&config),
        DockerEntry::decl(&config),
        FileEntry::decl(&config),
        LocalDatabases::decl(&config),
        RemovalKind::decl(&config),
        RemovalItem::decl(&config),
        RemovalPlan::decl(&config),
        RemovalReport::decl(&config),
        UpdateStatus::decl(&config),
        DownloadProgress::decl(&config),
        AiProvider::decl(&config),
        AiModel::decl(&config),
        AiChoice::decl(&config),
        AiSettings::decl(&config),
        Usage::decl(&config),
        ViewColumn::decl(&config),
        ChartKind::decl(&config),
        ChartTheme::decl(&config),
        ResultView::decl(&config),
        ChangeState::decl(&config),
        ChangeWarning::decl(&config),
        Proposal::decl(&config),
        Change::decl(&config),
        Approval::decl(&config),
        Applied::decl(&config),
        AnswerPart::decl(&config),
        AnswerEnd::decl(&config),
        MessageContent::decl(&config),
        Message::decl(&config),
        Conversation::decl(&config),
        ChatEnd::decl(&config),
        SharedRows::decl(&config),
        RowsDecision::decl(&config),
        AiEvent::decl(&config),
    ];
    let mut file = String::from("// Generated from Rust by `bindings.rs`. Do not edit.\n");
    for declaration in declarations {
        file.push_str("\nexport ");
        file.push_str(&declaration);
        file.push('\n');
    }
    file
}

#[test]
fn bindings_are_up_to_date() {
    let generated = generate();
    if std::env::var_os("UPDATE_BINDINGS").is_some() {
        std::fs::write(PATH, &generated).unwrap();
    }
    // Windows checkouts may use other line endings.
    let committed = std::fs::read_to_string(PATH).unwrap().replace("\r\n", "\n");
    assert!(
        committed == generated,
        "run UPDATE_BINDINGS=1 cargo test -p dbee-desktop"
    );
}

// The generated types describe what `serde` really sends.
#[test]
fn json_has_the_declared_shape() {
    let connection = Connection {
        id: ConnectionId("1".into()),
        settings: ConnectionDraft {
            name: "n".into(),
            color: None,
            environment: None,
            read_only: true,
            params: ConnectionParams::Redis {
                host: "h".into(),
                port: 1,
                database: 0,
                user: None,
                tls: false,
                root_certificate: None,
            },
            ssh: None,
            query_timeout_seconds: Some(30),
        },
        analysis: None,
    };
    assert_eq!(
        serde_json::to_string(&connection).unwrap(),
        r#"{"id":"1","name":"n","color":null,"environment":null,"readOnly":true,"params":{"kind":"redis","host":"h","port":1,"database":0,"user":null,"tls":false,"rootCertificate":null},"ssh":null,"queryTimeoutSeconds":30,"analysis":null}"#
    );
    let set = serde_json::from_str::<SecretInput>(r#"{"action":"set","value":"s"}"#);
    assert!(matches!(set, Ok(SecretInput::Set(secret)) if secret == "s"));
    let page = serde_json::from_str::<PageRequest>(r#"{"offset":0,"limit":10}"#);
    assert_eq!(page.unwrap(), PageRequest::new(0, 10));
}
