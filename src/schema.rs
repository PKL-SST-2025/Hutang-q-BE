// @generated automatically by Diesel CLI.

diesel::table! {
    debts (id) {
        id -> Int4,
        user_id -> Int4,
        name -> Text,
        #[sql_name = "type"]
        type_ -> Text,
        method -> Text,
        date -> Timestamp,
        amount -> Int4,
        is_checked -> Nullable<Bool>,
        created_at -> Nullable<Timestamp>,
    }
}

diesel::table! {
    users (id) {
        id -> Int4,
        username -> Varchar,
        email -> Varchar,
        password_hash -> Varchar,
        created_at -> Timestamp,
        full_name -> Nullable<Text>,
        date_of_birth -> Nullable<Date>,
        address -> Nullable<Text>,
        city -> Nullable<Text>,
        postal_code -> Nullable<Text>,
        country -> Nullable<Text>,
    }
}

diesel::joinable!(debts -> users (user_id));

diesel::allow_tables_to_appear_in_same_query!(
    debts,
    users,
);
