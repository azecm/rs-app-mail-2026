use crate::db::t_boxes::DBBox;
use shared::{
    DataAttachments, DataFileItem, DataFileType, DataMailAddress, DataMessageBoxed, DataMessageSrc,
};

pub fn transport_messages(r: &DBBox) -> DataMessageBoxed {
    Box::new(DataMessageSrc {
        idb: r.idb,
        content: r.content.clone(),
        subject: r.subject.clone(),
        order: r.created_at.timestamp() as u64,
        has_source: !r.source_file.is_empty(),
        date: r.created_at.format("%d.%m.%Y %T").to_string(),
        sender: DataMailAddress {
            address: r.sender.0.address.clone(),
            name: r.sender.0.name.clone(),
        },
        recipient: DataMailAddress {
            address: r.recipient.0.address.clone(),
            name: r.recipient.0.name.clone(),
        },
        attachments: r.attachments.clone().map(|r| DataAttachments {
            key: r.0.key.clone(),
            list: r
                .0
                .list
                .iter()
                .map(|r| DataFileItem {
                    type_: DataFileType::Index(r.id),
                    size: r.size,
                    file_name: r.file_name.clone(),
                })
                .collect::<Vec<_>>(),
        }),
    })
}
